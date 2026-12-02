// NGC-1980 air defence unit models, real-world metres, flat-shaded Lambert, weathered at bake time (kit.js).
// Local frame: +y up, front along -z, origin on the ground (or the deck) under the turret ring.
//
// Every builder returns a THREE.Group whose userData is the contract with brain.js / war.js:
//   type     DEF key ('vads' | 'shilka' | 'ciws' | 'sparrow' | 'talon' | 'lance')
//   yaw      Group turning about y (traverse);  pitch: Group turning about x (elevation, + = up), child of yaw
//   spin     [Group] barrel clusters, spun about their local z
//   radar    Group spun about y while searching (null if none); dish: Group tilted to the target while tracking
//   muzzles  [Vector3] in the pitch frame;  cells: [{ cover, pos }] missile cells in the pitch frame
//   lamp     the tell lamp (MeshBasic, its own material); flashes: [Mesh] muzzle flash stars (hidden)
//   team     the team-colour material (war.js recolours by identity);  glow: emissive material (LANCE seams, lens)
//   lens     LANCE emitter tip in the pitch frame;  vents: radiator points in the yaw frame
import * as THREE from 'three';
import { paint, lam, basic, box, cyl, prism, prismZ, sphere, group, star, bake } from './kit.js';
import { buildM113Mesh } from '../armor/m113model.js';   // the M163's M741A1 carrier (ngc/look-armor)
import { buildSA2Site } from './sam_sa2.js';   // (ngc/look-sams) the SA-2 battery
import { loftGeo, lathe, rbox, stationList, pl } from '../armor/armorloft.js';   // (ngc/look-armor shape pass: smooth lofts / turned parts for the ZSU-23-4 and the M163 turret)
const mesh = (p, m, geo) => { const o = new THREE.Mesh(geo, m); p.add(o); return o; };
// a plate from a side profile [[z, y]...] extruded w thick along x, centred on x0, with rolled (bevelled) edges
const plate = (p, m, prof, w, x0 = 0) => { const g = new THREE.ExtrudeGeometry(new THREE.Shape(prof.map(([z, y]) => new THREE.Vector2(z, y))), { depth: w - 0.016, bevelEnabled: true, bevelThickness: 0.008, bevelSize: 0.008, bevelSegments: 2 }); g.rotateY(-Math.PI / 2); g.translate(x0 + w / 2 - 0.008, 0, 0); return mesh(p, m, g); };

const TEAM = { 0: 0xc8c8bc, 1: 0x33bbff, 2: 0xff3322 };
const teamMat = side => lam(TEAM[side], { emissive: side === 1 ? 0x0a2a44 : side === 2 ? 0x440a06 : 0x222222 });
const V = (x, y, z) => new THREE.Vector3(x, y, z);
let SEED = 1;

// shared paints
const P = {
  od: paint(0x4b5132), odDark: paint(0x3a3f28), sovGreen: paint(0x4f5a38), sovDark: paint(0x3b4429),
  track: paint(0x2b2a27, 0.6, { chip: 0 }), rubber: paint(0x1c1c1b, 0.4, { chip: 0 }), steel: paint(0x55585a, 0.8), gun: paint(0x232425, 0.5, { mud: 0 }),
  black: paint(0x151617, 0.3, { mud: 0 }), haze: paint(0x8a9298, 0.7, { mud: 0.2 }), white: paint(0xf4f3ee, 0.5, { mud: 0.1 }), deckGrey: paint(0x5d646a, 0.6, { mud: 0 }),
  stencil: paint(0xd8d6c8, 0.2, { mud: 0.3, chip: 0 }), red: paint(0xa0281e, 0.4, { mud: 0 }), yellow: paint(0xb89a2a, 0.5),
  canvas: paint(0x5c5a3c, 0.8), skin: paint(0xb98e6c, 0.2, { mud: 0, chip: 0 }), helmet: paint(0x46492f, 0.5, { mud: 0 }),
  rwGreen: paint(0x4d553a), rwDark: paint(0x30352a), rwSand: paint(0x8a7d5c), glass: paint(0x1c2a33, 0.1, { mud: 0, chip: 0 }),
  ceramic: paint(0xd3d1c9, 0.35, { mud: 0.6, chip: 0.4 }), composite: paint(0x2a2d31, 0.4, { mud: 0.4 }), lensDark: paint(0x0d1418, 0.1, { mud: 0, chip: 0 }),
  rust: paint(0x6a4a30, 1),
};
const lampMat = c => basic(c);
const flashMat = () => basic(0xffd890, { transparent: true, opacity: 0.95, blending: THREE.AdditiveBlending, depthWrite: false, side: THREE.DoubleSide });

// a muzzle flash: two crossed quads with a star-ish shape, hidden until a round goes
function flash(p, x, y, z, s = 1) {
  const g = new THREE.Group(); g.position.set(x, y, z); p.add(g);
  const sh = new THREE.Shape(); for (let i = 0; i < 12; i++) { const a = i / 12 * Math.PI * 2, r = (i % 2 ? 0.18 : 0.5) * s; sh[i ? 'lineTo' : 'moveTo'](Math.cos(a) * r, Math.sin(a) * r); }
  const m = flashMat();
  const front = new THREE.Mesh(new THREE.ShapeGeometry(sh), m); g.add(front);
  for (const ry of [0, Math.PI / 2]) { const q = new THREE.Mesh(new THREE.PlaneGeometry(0.5 * s, 1.6 * s).rotateX(Math.PI / 2).translate(0, 0, -0.7 * s), m); q.rotation.z = ry; g.add(q); }
  g.visible = false; return g;
}
// a six-barrel rotary cluster along -z, centred on the group origin; returns the spinning group
function rotary(p, len, rb, rc, { clamps = 2, housing = 0.22 } = {}) {
  const sp = group(p); sp.userData.part = true;
  for (let i = 0; i < 6; i++) { const a = i / 6 * Math.PI * 2; cyl(sp, P.gun, rb, rb * 1.15, len, Math.cos(a) * rc, Math.sin(a) * rc, -len / 2, 'z', 6); }
  for (let k = 0; k < clamps; k++) cyl(sp, P.steel, rc + rb * 1.6, rc + rb * 1.6, 0.06, 0, 0, -len * (k + 1) / (clamps + 1), 'z', 10);
  cyl(sp, P.gun, rc + rb * 1.2, rc + rb * 1.2, 0.05, 0, 0, -len + 0.06, 'z', 10);   // muzzle clamp
  cyl(p, P.gun, housing, housing, 0.5, 0, 0, 0.2, 'z', 10);                           // the rotor housing (does not spin)
  return sp;
}
// tracks for a tracked hull: both sides; road wheels, sprocket front, idler rear, links with grousers
function tracks(p, { xc, w, n, r, zA, zB, sprZ, sprY, sprR, idlZ, idlY, idlR, mat = P.track, wheel = P.od, rollers = 0 }) {
  for (const sd of [-1, 1]) {
    const x = sd * xc;
    for (let i = 0; i < n; i++) {
      const z = zA + (zB - zA) * i / (n - 1);
      cyl(p, P.rubber, r, r, w * 0.82, x, r + 0.05, z, 'x', 12);
      cyl(p, wheel, r * 0.72, r * 0.72, w * 0.86, x, r + 0.05, z, 'x', 10);
      cyl(p, P.steel, r * 0.22, r * 0.22, w * 0.92, x, r + 0.05, z, 'x', 6);
    }
    for (let i = 0; i < rollers; i++) { const z = zA + (zB - zA) * (i + 0.5) / rollers; cyl(p, P.steel, 0.1, 0.1, w * 0.5, x, sprY + sprR * 0.55, z, 'x', 8); }
    // sprocket and idler, with the track wrapped round them
    cyl(p, mat, sprR + 0.06, sprR + 0.06, w, x, sprY, sprZ, 'x', 12); cyl(p, P.steel, sprR * 0.85, sprR * 0.85, w * 1.04, x, sprY, sprZ, 'x', 9);
    for (let k = 0; k < 9; k++) { const a = k / 9 * Math.PI * 2; box(p, P.gun, w * 1.06, 0.09, 0.09, x, sprY + Math.sin(a) * sprR * 0.9, sprZ + Math.cos(a) * sprR * 0.9, a); }
    cyl(p, mat, idlR + 0.06, idlR + 0.06, w, x, idlY, idlZ, 'x', 12); cyl(p, P.steel, idlR * 0.8, idlR * 0.8, w * 1.04, x, idlY, idlZ, 'x', 9);
    const run = (z0, y0, z1, y1, out) => {   // a straight run of links between two points (+ grousers on the outside)
      const L = Math.hypot(z1 - z0, y1 - y0), a = Math.atan2(y1 - y0, z1 - z0);
      box(p, mat, w, 0.07, L, x, (y0 + y1) / 2, (z0 + z1) / 2, -a);
      const n = Math.floor(L / 0.17);
      for (let k = 0; k < n; k++) { const t = (k + 0.5) / n; box(p, P.gun, w * 0.96, 0.045, 0.05, x, y0 + (y1 - y0) * t + Math.cos(a) * out * 0.05, z0 + (z1 - z0) * t - Math.sin(a) * out * 0.05, -a); }
    };
    // the end wheels, front (-z) and rear, whichever of sprocket / idler they are
    const [fz, fy, fr, rz, ry, rr] = sprZ < idlZ ? [sprZ, sprY, sprR, idlZ, idlY, idlR] : [idlZ, idlY, idlR, sprZ, sprY, sprR];
    run(zA, 0.035, zB, 0.035, -1);                                                       // ground run
    run(fz + 0.02, fy - fr - 0.05, zA, 0.035, -1); run(zB, 0.035, rz - 0.02, ry - rr - 0.05, -1);
    run(fz, fy + fr + 0.05, rz, ry + rr + 0.05, 1);                                      // top run
  }
}
// a seated crewman (open turret / hatch): torso, arms on the controls, head in a helmet
function crewman(p, x, y, z, kit, helm, { soviet = false } = {}) {
  const g = group(p, x, y, z);
  box(g, kit, 0.44, 0.55, 0.3, 0, 0.28, 0); box(g, kit, 0.12, 0.4, 0.12, -0.25, 0.3, -0.12, 0.6); box(g, kit, 0.12, 0.4, 0.12, 0.25, 0.3, -0.12, 0.6);
  box(g, P.skin, 0.2, 0.22, 0.2, 0, 0.68, 0);
  if (soviet) { sphere(g, helm, 0.15, 0, 0.78, 0.01, 8, 5, Math.PI * 2, Math.PI / 2); box(g, helm, 0.34, 0.06, 0.3, 0, 0.75, 0.02); }   // padded tanker's helmet
  else { sphere(g, helm, 0.17, 0, 0.76, 0, 9, 5, Math.PI * 2, Math.PI / 2); cyl(g, helm, 0.19, 0.19, 0.03, 0, 0.76, 0, 'y', 9); }   // M1 steel pot with its brim
  return g;
}
function finish(g, ud, opts) { g.userData = ud; bake(g, { seed: SEED++, ...opts }); return g; }

// =========================================================================== M163 VADS (player, command 2)
// The M741A1 carrier IS the M113A2 hull model (units/armor/m113model.js, variant 'm741': one blueprint-built hull for
// both, TM 55-2350-224-14 figs. 1-4 / 1-16, PD). The one-man open turret from fig. 1-16 (traced at 181 px/m): ring on
// the roof centre (turret base z -0.80..0.75 -> ring z -0.02), side shields sloping up from the roof at the front to the
// 104.8 in (2.66 m) top, the six-barrel 20 mm M168 on the left of the gunner with its axis 2.40 m up and the muzzles at
// z -1.65, the AN/VPS-2 range-only radar on the right. 1980 US Army: MERDC paint (the hull model's), bumper codes.
export function buildVADS(side = 1) {
  const g = new THREE.Group(), team = teamMat(side), hull = group(g); hull.userData.part = true;
  const carrier = buildM113Mesh({ variant: 'm741', codes: ['5-52ADA', 'A-23'], seed: 4.1, dirt: 0.8 }); carrier.animate({}); g.add(carrier.group);
  const roof = 1.85, RZ = -0.02;
  // the team air-recognition panel on the rear deck (war.js recolours it by identity)
  { const pnl = box(hull, team, 0.9, 0.02, 0.6, -0.4, roof + 0.012, 1.4); pnl.userData.keep = true; }
  // turret: ring on the roof, open tub between sloped side shields, the gunner, the gun on the left, the radar pod on the
  // right (ngc/look-armor shape pass: the cast ring turned, the shields as plates with rolled edges, the housings rounded,
  // the AN/VPS-2 pod a turned can with its domed radome; baked smooth)
  const yaw = group(g, 0, roof, RZ); yaw.userData.part = true;
  mesh(yaw, P.od, lathe([[0, 0], [0.85, 0, 1], [0.85, 0.05], [0.81, 0.13, 1], [0.78, 0.15, 1], [0, 0.15]], 36));
  for (const sd of [-1, 1]) plate(yaw, P.od, [[-0.82, 0.05], [-0.14, 0.81], [0.74, 0.81], [0.74, 0.05]], 0.05, sd * 0.78);   // side shields (fig. 1-16 outline)
  mesh(yaw, P.od, rbox(1.6, 0.62, 0.05, 0.02).translate(0, 0.36, 0.72));                                    // rear plate of the tub
  mesh(yaw, P.steel, rbox(0.5, 0.06, 0.4, 0.02).translate(0.15, 0.32, 0.3));                                // the gunner's seat pan
  crewman(yaw, 0.15, 0.32, 0.32, P.od, P.helmet);
  mesh(yaw, P.odDark, rbox(0.46, 0.34, 0.38, 0.06).translate(0.15, 0.62, -0.08));                           // sight head (M61 gyro lead-computing sight)
  box(yaw, P.glass, 0.36, 0.22, 0.03, 0.15, 0.68, -0.28, -0.2);
  const pitch = group(yaw, -0.32, 0.55, -0.2); pitch.userData.part = true;
  cyl(pitch, P.od, 0.16, 0.16, 0.7, 0, 0, 0, 'x', 16);                                                      // trunnion
  mesh(pitch, P.odDark, rbox(0.46, 0.42, 0.9, 0.07).translate(-0.08, -0.04, 0.25));                         // feeder / receiver housing
  cyl(pitch, P.odDark, 0.34, 0.34, 0.5, -0.08, -0.22, 0.72, 'x', 20);                                        // linkless ammunition drum stub
  const sp = group(pitch, -0.08, 0.02, 0.1); const barrels = rotary(sp, 1.52, 0.034, 0.09, { clamps: 2, housing: 0.2 });
  const radar = group(pitch, 0.85, 0.12, -0.15); radar.userData.part = true;                              // AN/VPS-2 range-only radar on the right
  mesh(pitch, P.od, rbox(0.4, 0.12, 0.12, 0.03).translate(0.6, 0.0, -0.1));
  mesh(radar, P.od, lathe([[0, -0.21], [0.27, -0.21, 1], [0.27, -0.17], [0.24, -0.14, 1], [0.24, 0.21]], 20).rotateX(-Math.PI / 2));   // the pod can, its flange at the rear
  mesh(radar, P.odDark, lathe([[0.24, 0.21], [0.235, 0.27], [0.2, 0.35], [0.12, 0.41], [0, 0.43]], 20).rotateX(-Math.PI / 2));   // the radome forward
  const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.06, 6, 4), lampMat(0xffaa22)); lamp.position.set(0.15, 0.9, 0.05); yaw.add(lamp);
  const muz = -1.44;   // (barrels run from the spinner at 0.1 to -1.42)
  const fl = flash(pitch, -0.08, 0.02, muz, 0.7);
  return finish(g, { type: 'vads', yaw, pitch, spin: [barrels], radar: null, dish: null, muzzles: [V(-0.08, 0.02, muz)], lamp, flashes: [fl], team, h: 2.66, carrier }, { smooth: true });
}

// =========================================================================== ZSU-23-4 SHILKA (player: Soviet contingent)
// Blueprint (ngc/look-armor): FM 100-2-3 (HQDA 1991, PD) 6.5 x 3.1 m, 2.60 m (radar down) / 3.75 m (radar up); the US
// recognition graphic on Commons (File:ZSU234graphic2.gif, PD; docs/ngc1980/reference/zsu-23-4/) traced at 35.2 px/m
// (2.8 cm/px): six roadwheels at a 0.77 m pitch (hubs 0.37 m), front idler, rear sprocket, hull z -3.11..3.39 about the
// wheel centre, hull roof 1.66 m, turret roof 2.51 m, the dish centre ~3.37 m over the turret rear; the MHM Dresden
// side photo (CC BY-SA 3.0, LutzBruno) for the hull boxes and turret proportions. Frame origin: ground, midway between
// roadwheels 1 and 6 (the turret ring 0.2 m aft of it). Soviet green, red star, white turret number.
export function buildShilka(side = 1) {
  const g = new THREE.Group(), team = teamMat(side), hull = group(g); hull.userData.part = true;
  const roof = 1.66, belly = 0.40, F = -3.11, R = 3.39, sh = 0.82;   // sh: the upper hull's floor over the tracks
  // hull (ngc/look-armor shape pass: smooth lofts with welded-plate edges instead of the two extruded prisms): the lower
  // hull between the tracks (lower front plate, belly, rear), the full-width upper hull over the tracks (the side photo:
  // a flat hull side above the track top) with the sloped glacis and the rear plate
  const topH = pl([[F, 0.95], [F + 0.45, roof], [R - 0.08, roof], [R, roof - 0.2]]), lowH = pl([[F, 0.62], [F + 0.4, belly], [R - 0.45, belly], [R, 0.62]]);
  mesh(hull, P.sovGreen, loftGeo(z => { const t = Math.min(topH(z) - 0.01, sh + 0.15), b = lowH(z); return { T: t, B: b, W: 1.05, ym: b + 0.5 * (t - b), nT: 10, nB: 14 }; }, stationList([[F + 0.004, F + 0.6, 0.04], [F + 0.6, R - 0.6, 0.5], [R - 0.6, R, 0.04]]), { n: 32 }));
  mesh(hull, P.sovGreen, loftGeo(z => { const t = Math.max(sh + 0.003, topH(z)); return { T: t, B: sh, W: 1.5, ym: Math.min(sh + 0.03, (sh + t) / 2), nT: 16, nB: 20 }; }, stationList([[F, F + 0.6, 0.03], [F + 0.6, R - 0.3, 0.5], [R - 0.3, R, 0.03]]), { n: 40 }));
  tracks(hull, { xc: 1.24, w: 0.38, n: 6, r: 0.30, zA: -1.92, zB: 1.92, sprZ: 2.68, sprY: 0.61, sprR: 0.28, idlZ: -2.68, idlY: 0.67, idlR: 0.27, wheel: P.sovGreen });   // drive at the rear (traced)
  for (const sd of [-1, 1]) for (const [z, l] of [[-1.7, 1.0], [-0.4, 1.2], [1.0, 1.1]]) mesh(hull, P.sovDark, rbox(0.12, 0.5, l, 0.025).translate(sd * 1.52, 1.18, z));   // boxes on the hull sides
  mesh(hull, P.sovDark, rbox(0.8, 0.12, 0.6, 0.03).translate(-0.6, roof + 0.05, F + 0.75)); mesh(hull, P.sovGreen, lathe([[0, 0], [0.3, 0, 1], [0.3, 0.05], [0.24, 0.07], [0, 0.075]], 18).translate(-0.55, roof + 0.05, F + 0.85));   // driver's hatch (front left)
  for (const sd of [-1, 1]) { mesh(hull, P.steel, rbox(0.2, 0.16, 0.12, 0.03).translate(sd * 0.85, 1.12, F - 0.02)); cyl(hull, P.glass, 0.05, 0.05, 0.04, sd * 0.85, 1.12, F - 0.09, 'z', 12); }
  for (let i = 0; i < 7; i++) mesh(hull, P.sovDark, rbox(1.6, 0.03, 0.06, 0.01).translate(0, roof + 0.02, 2.35 + i * 0.13));         // engine deck louvres
  for (const sd of [-1, 1]) cyl(hull, P.steel, 0.12, 0.12, 0.3, sd * 0.7, 0.85, R + 0.05, 'z', 14);
  for (const sd of [-1, 1]) mesh(hull, P.sovDark, rbox(0.22, 0.42, 0.75, 0.04).translate(sd * 1.25, roof + 0.21, 2.75));              // fuel drums / boxes at the back
  // turret: the big welded box, one loft along z (side trace: front plate at z -1.85 hull, the roof hump 2.32..2.57 m, the
  // sloped rear 2.0; sides leaning in, the corners chamfered), ring 0.2 m aft of the wheel centre (traced: body z -1.9..2.4)
  const yaw = group(g, 0, roof, 0.2); yaw.userData.part = true;
  const tT = pl([[-2.05, 0.45], [-1.97, 0.70], [-1.2, 0.66], [-0.4, 0.78], [0.0, 0.89], [0.5, 0.88], [0.85, 0.66], [1.7, 0.52], [1.85, 0.30]]), tW = pl([[-2.05, 1.32], [-1.85, 1.45], [1.6, 1.45], [1.85, 1.34]]);
  mesh(yaw, P.sovGreen, loftGeo(z => ({ T: tT(z), B: 0.05, W: tW(z), ym: 0.26, nT: 9, nB: 16, lean: 0.10 }), stationList([[-2.05, -1.8, 0.03], [-1.8, 1.6, 0.1], [1.6, 1.85, 0.03]]), { n: 40 }));
  for (const sd of [-1, 1]) mesh(yaw, P.sovDark, rbox(0.12, 0.45, 2.2, 0.03).translate(sd * 1.5, 0.5, 0.3));                              // side panniers
  mesh(yaw, P.sovDark, rbox(1.6, 0.15, 0.8, 0.04).translate(0, 0.92, 0.6));
  for (const sd of [-1, 1]) mesh(yaw, P.sovGreen, lathe([[0, 0], [0.3, 0, 1], [0.3, 0.06], [0.24, 0.09], [0, 0.095]], 18).translate(sd * 0.6, 0.87, 0.1));   // commander's / gunner's hatches
  crewman(yaw, -0.6, 0.62, 0.1, P.sovDark, P.helmet, { soviet: true });
  for (const sd of [-1, 1]) for (let i = 0; i < 3; i++) mesh(yaw, P.black, rbox(0.12, 0.09, 0.08, 0.015).translate(sd * 0.6 + (i - 1) * 0.16, 1.02, -0.25));   // periscopes
  mesh(yaw, P.black, rbox(0.7, 0.2, 0.12, 0.03).translate(0.55, 0.95, -0.55));                                                              // optical sight box
  for (const sd of [-1, 1]) star(yaw, P.red, 0.24, sd * 1.565, 0.5, -0.6, sd * Math.PI / 2);
  for (const sd of [-1, 1]) for (let k = 0; k < 3; k++) box(yaw, P.stencil, 0.02, 0.24, 0.13, sd * 1.565, 0.52, 0.25 + k * 0.2);   // turret number
  { const pnl = box(yaw, team, 0.8, 0.02, 0.5, 0.5, 0.62, 1.3); pnl.userData.keep = true; }
  // quad 23 mm (2A7) in a recess at the front: the gun cradle pitches; each barrel turned from its section (cooling jacket,
  // barrel, slotted flash hider)
  const pitch = group(yaw, 0, 0.65, -1.9); pitch.userData.part = true;   // gun axis 2.31 m (traced); muzzles ~1 m ahead of the hull at 0 deg
  mesh(pitch, P.sovDark, rbox(1.6, 0.6, 0.6, 0.07).translate(0, 0, 0.15)); cyl(pitch, P.sovGreen, 0.2, 0.2, 2.2, 0, -0.05, 0.2, 'x', 16);
  const muzzles = [], flashes = [];
  const bar = lathe([[0, -0.05], [0.078, -0.05, 1], [0.078, 0.85, 1], [0.045, 0.9], [0.035, 1.0], [0.032, 2.04, 1], [0.05, 2.06, 1], [0.05, 2.28, 1], [0.03, 2.28, 1], [0.03, 2.12]], 14).rotateX(-Math.PI / 2);
  for (const x of [-0.62, 0.62]) for (const y of [-0.12, 0.18]) {
    mesh(pitch, P.gun, bar.clone().translate(x, y, 0.05));
    muzzles.push(V(x, y, -2.28)); flashes.push(flash(pitch, x, y, -2.3, 0.55));
  }
  // RPK-2 (Tobol) dish on its mast at the back of the turret: spins searching, faces the target when tracking. The dish a
  // turned paraboloid shell (0.5 m radius, 0.19 m deep) with a rolled rim, concave side forward
  const radar = group(yaw, 0, 0.85, 1.25); radar.userData.part = true;
  mesh(radar, P.sovDark, lathe([[0, 0], [0.16, 0, 1], [0.12, 0.65, 1], [0.1, 0.65, 1], [0, 0.65]], 12));
  const dish = group(radar, 0, 0.82, 0); dish.userData.part = true;
  { const pr = []; for (let k = 0; k <= 8; k++) { const r = 0.5 * k / 8; pr.push([r, 0.76 * r * r]); }   // the back, out to the rim
    pr.push([0.52, 0.2, 1], [0.5, 0.215, 1]); for (let k = 8; k >= 0; k--) { const r = 0.48 * k / 8; pr.push([r, 0.02 + 0.76 * r * r]); }   // the rolled rim, the reflecting face back to the vertex (focus 0.33 m: the feed horn)
    mesh(dish, P.sovGreen, lathe(pr, 24).rotateX(-Math.PI / 2)); }
  cyl(dish, P.steel, 0.025, 0.025, 0.5, 0, 0, -0.05, 'z', 6); cyl(dish, P.sovDark, 0.08, 0.08, 0.12, 0, 0, -0.32, 'z', 10);   // feed horn
  for (const sd of [-1, 1]) cyl(dish, P.steel, 0.015, 0.015, 0.5, sd * 0.16, 0, -0.1, 'z', 6).rotation.y = sd * 0.5;
  const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.07, 6, 4), lampMat(0xffaa22)); lamp.position.set(-0.9, 1.0, 0.9); yaw.add(lamp);
  return finish(g, { type: 'shilka', yaw, pitch, spin: [], radar, dish, muzzles, lamp, flashes, team, h: 3.1 }, { smooth: true });
}

// =========================================================================== Phalanx Mk 15 Block 0 (1980)
// The one Phalanx model (ALBATROSS sponsons as war.js mounts through naval/mounts.js buildPhalanx, and as DEFENCE units
// through brain.js refitCarrier). Proportions from the dated DoD photo of a Block 0 on USS Saratoga's forward port
// sponson (5 Nov 1986, docs/ngc1980/reference/ciws-sparrow), scaled on the published 4.7 m overall height (279 px/m);
// the M61A1's barrels 1.52 m (59.8 in). From the sponson deck: the square barbette (1.15 m), the round training base
// (0.18 m), the truncated-pyramid elevating cradle (1.54 m; 1.22 m square at the foot, 0.89 m at the top, access doors),
// the barrel-shaped white radome (1.04 m across, 1.40 m tall, a 0.43 m dome); the six bare barrels with their mid and
// muzzle clamps project from the cradle's front face under the radome (Block 0: no muzzle shroud, no FLIR); the
// 989-round drum behind the gun. Radome and gun elevate together (the pitch group); the cradle trains (the yaw group).
export function buildCIWS(side = 1) {
  const g = new THREE.Group(), team = teamMat(side), base = group(g); base.userData.part = true;
  const BB = 1.15, TB = 0.18, CR = 1.54, RD = 1.04, RH = 1.40, DH = 0.43;
  box(base, P.haze, 1.6, BB, 1.6, 0, BB / 2, 0);                                                                     // barbette
  for (const sd of [-1, 1]) { box(base, P.deckGrey, 1.64, 0.06, 0.06, 0, BB - 0.03, sd * 0.79); box(base, P.deckGrey, 0.06, 0.06, 1.64, sd * 0.79, BB - 0.03, 0); }   // top flange
  box(base, P.haze, 0.9, 0.7, 0.03, 0.2, 0.55, 0.81);                                                                // access panel
  cyl(base, P.deckGrey, 1.0, 1.02, TB, 0, BB + TB / 2, 0, 'y', 20);                                                  // training base
  for (let i = 0; i < 16; i++) { const a = i / 16 * Math.PI * 2; cyl(base, P.steel, 0.03, 0.03, 0.05, Math.cos(a) * 0.95, BB + TB + 0.02, Math.sin(a) * 0.95, 'y', 5); }   // hold-down bolts
  const yaw = group(g, 0, BB + TB, 0); yaw.userData.part = true;
  // the elevating cradle: a truncated square pyramid with the trunnion block on top
  { const geo = new THREE.CylinderGeometry(0.89 / Math.SQRT2, 1.22 / Math.SQRT2, CR, 4, 1).rotateY(Math.PI / 4); const m = new THREE.Mesh(geo, P.haze); m.position.y = CR / 2; yaw.add(m); }
  for (const [x, y, z, w, h] of [[0.3, 0.55, 0.585, 0.32, 0.32], [0.3, 1.05, 0.52, 0.3, 0.3], [-0.25, 0.75, 0.56, 0.3, 0.42]]) box(yaw, P.deckGrey, w, h, 0.02, x, y, z, -0.11);   // access doors (aft face)
  for (const sd of [-1, 1]) box(yaw, P.deckGrey, 0.02, 0.4, 0.3, sd * 0.56, 0.5, -0.1, 0, 0, sd * 0.11);           // side doors
  { const pnl = box(yaw, team, 0.42, 0.14, 0.02, 0, 0.32, -0.6, 0.11); pnl.userData.keep = true; }                  // team plate (front face)
  const pitch = group(yaw, 0, CR - 0.15, -0.05); pitch.userData.part = true;   // trunnions in the cradle's top: the radome sits on it
  const R0 = 0.17;   // radome foot above the trunnion axis
  cyl(pitch, P.haze, 0.13, 0.13, 0.95, 0, 0, 0, 'x', 10);                                                          // trunnion
  box(pitch, P.haze, 0.86, 0.12, 0.86, 0, R0 - 0.06, 0.05);                                                         // radome ring / electronics deck
  cyl(pitch, P.white, RD / 2, RD / 2, RH, 0, R0 + RH / 2, 0.05, 'y', 20);                                            // the radome
  sphere(pitch, P.white, RD / 2, 0, R0 + RH, 0.05, 20, 8, Math.PI * 2, Math.PI / 2).scale.set(1, DH / (RD / 2), 1);
  for (let k = 0; k < 5; k++) box(pitch, P.stencil, 0.08, 0.03, 0.03, RD / 2 * 0.98, R0 + 0.25 + k * 0.26, 0.05);        // grab handles up the side
  box(pitch, P.steel, 0.02, RH - 0.1, 0.02, 0, R0 + RH / 2, 0.05 - RD / 2 - 0.005);                                  // the radome's seam (front)
  // the gun: the M61A1 on the cradle's front face under the radome, the drum behind it
  cyl(pitch, P.gun, 0.22, 0.22, 0.75, 0, -0.12, 0.05, 'z', 12);                                                       // gun housing / feed
  cyl(pitch, P.steel, 0.36, 0.36, 0.9, 0, -0.1, 0.75, 'z', 14); cyl(pitch, P.deckGrey, 0.37, 0.37, 0.04, 0, -0.1, 1.2, 'z', 14);   // 989-round drum
  const sp = group(pitch, 0, -0.12, -0.32); const barrels = rotary(sp, 1.52, 0.03, 0.085, { clamps: 1, housing: 0.17 });
  box(pitch, P.black, 0.3, 0.05, 0.02, 0, R0 + 0.55, 0.05 - RD / 2 - 0.01);                                                // search antenna window band
  const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.05, 6, 4), lampMat(0xffaa22)); lamp.position.set(0, R0 + RH + DH + 0.03, 0.05); pitch.add(lamp);
  const fl = flash(pitch, 0, -0.12, -1.86, 0.7);
  return finish(g, { type: 'ciws', yaw, pitch, spin: [barrels], radar: null, dish: null, muzzles: [V(0, -0.12, -1.86)], lamp, flashes: [fl], team, h: 4.7 }, { mudH: 0.01 });
}

// =========================================================================== NATO Sea Sparrow GMLS Mk 29 (1980)
// The one Sea Sparrow launcher (as above, naval/mounts.js buildSeaSparrow wraps it). Layout from the US Navy drawing
// of the GMLS Mk 29 Mod 0 (18 Mar 1975) and the NSSMS components chart (Jan 1979): a cylindrical pedestal on a deck
// plate; the trainer carries a central yoke with the elevation trunnions, and the elevating assembly is two four-cell
// pods (2 x 2) either side of it, 4.0 m long for the 3.66 m RIM-7H with its folding wings, frangible covers at the front,
// blow-out plates aft. Sizes INFERRED from the drawings' proportions on the 0.38 m cell (the RIM-7H's folded span) - no
// dimensioned Mk 29 figure is public.
export function buildSparrow(side = 1) {
  const g = new THREE.Group(), team = teamMat(side), base = group(g); base.userData.part = true;
  box(base, P.deckGrey, 2.3, 0.05, 2.3, 0, 0.025, 0);                                                                 // deck plate
  cyl(base, P.haze, 0.62, 0.66, 0.95, 0, 0.5, 0, 'y', 16);                                                           // pedestal
  for (const sd of [-1, 1]) { box(base, P.deckGrey, 0.2, 0.28, 0.04, sd * 0.25, 0.5, 0.64); box(base, P.steel, 0.03, 0.12, 0.03, sd * 0.25, 0.5, 0.67); }   // access covers with latches
  const yaw = group(g, 0, 0.98, 0); yaw.userData.part = true;
  cyl(yaw, P.haze, 0.64, 0.64, 0.14, 0, 0.07, 0, 'y', 16);                                                            // trainer ring
  box(yaw, P.haze, 0.56, 0.95, 0.9, 0, 0.6, 0.05);                                                                    // central yoke
  { const pnl = box(yaw, team, 0.36, 0.14, 0.02, 0, 0.45, -0.41); pnl.userData.keep = true; }
  const pitch = group(yaw, 0, 1.0, 0.05); pitch.userData.part = true;
  cyl(pitch, P.haze, 0.12, 0.12, 0.62, 0, 0, 0, 'x', 10);                                                            // trunnion
  const C = 0.38, L = 4.0, PX = 0.28 + C;   // cell, pod length, pod centre offset
  const cells = [];
  for (const sd of [-1, 1]) {
    const x0 = sd * PX;
    box(pitch, P.haze, 2 * C + 0.06, 2 * C + 0.06, L, x0, 0, 0.2);                                                     // the pod
    for (const z of [-1.3, 0.0, 1.3]) box(pitch, P.steel, 2 * C + 0.1, 2 * C + 0.1, 0.07, x0, 0, 0.2 + z);           // stiffening bands
    box(pitch, P.haze, 0.08, 0.12, L * 0.9, sd * 0.28, 0.2, 0.2);                                                      // the arm to the yoke
    for (const ry of [-1, 1]) for (const rx of [-1, 1]) {
      const x = x0 + rx * C / 2, y = ry * C / 2;
      box(pitch, P.black, C * 0.86, C * 0.86, 0.04, x, y, 0.2 - L / 2 - 0.005);
      const cover = new THREE.Mesh(new THREE.BoxGeometry(C * 0.8, C * 0.8, 0.03), lam(0xece8de)); cover.position.set(x, y, 0.2 - L / 2 - 0.03); pitch.add(cover);
      cells.push({ cover, pos: V(x, y, 0.2 - L / 2 - 0.2) });
      box(pitch, P.steel, C * 0.9, C * 0.9, 0.03, x, y, 0.2 + L / 2 + 0.01); box(pitch, P.black, C * 0.66, C * 0.66, 0.03, x, y, 0.2 + L / 2 + 0.025);   // blow-out plates
    }
    box(pitch, P.yellow, 2 * C, 0.05, 0.02, x0, C - 0.04, 0.2 + L / 2 + 0.03);                                          // blast-area band
    box(pitch, P.stencil, 0.02, 0.1, 1.0, x0 + sd * (C + 0.035), 0.1, 0.2);                                              // stencil on the outboard face
    cyl(pitch, P.haze, 0.09, 0.09, 0.22, x0 - sd * 0.2, C + 0.11, -0.4, 'y', 8);                                       // the drawing's lifting lugs on top
  }
  const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.05, 6, 4), lampMat(0xffaa22)); lamp.position.set(0, 0.35, 1.2); pitch.add(lamp);
  return finish(g, { type: 'sparrow', yaw, pitch, spin: [], radar: null, dish: null, muzzles: [], cells, lamp, flashes: [], team, h: 2.9 }, { mudH: 0.01 });
}

// =========================================================================== RW TALON: seized modern 8x8 gun / missile truck
// A 2020s self-propelled gun-missile system on an 8x8 truck, brought back and refitted by the RUNAWAY: a white sensor
// pod bolted on the cab, cyan IFF strips, a crude machine stencil sprayed over the old markings. 9.6 m long.
// SEAWORLD: opts.mount = the same combat module on a ship's deck pedestal (no truck): the KRAKEN, the container ship
export function buildTalon(side = 2, opts = {}) {
  const g = new THREE.Group(), team = teamMat(side), body = group(g); body.userData.part = true;
  const iff = basic(0x7ff6ff), Wt = 2.55;
  if (!opts.mount) {
  // chassis rails, wheels on four axles, mudguards
  for (const sd of [-1, 1]) box(body, P.rwDark, 0.18, 0.32, 9.0, sd * 0.5, 1.0, 0.2);
  for (const z of [-3.35, -1.85, 1.55, 2.95]) for (const sd of [-1, 1]) {
    const x = sd * (Wt / 2 - 0.25);
    cyl(body, P.rubber, 0.6, 0.6, 0.44, x, 0.6, z, 'x', 14); cyl(body, P.rwGreen, 0.34, 0.34, 0.46, x, 0.6, z, 'x', 10);
    cyl(body, P.steel, 0.1, 0.1, 0.48, x, 0.6, z, 'x', 6); for (let k = 0; k < 14; k++) { const a = k / 14 * Math.PI * 2; box(body, P.rubber, 0.4, 0.05, 0.1, x, 0.6 + Math.sin(a) * 0.6, z + Math.cos(a) * 0.6, a); }   // tread blocks
    cyl(body, P.rwDark, 0.1, 0.1, Wt - 0.7, 0, 0.6, z, 'x', 6);
  }
  for (const sd of [-1, 1]) { box(body, P.rwGreen, 0.5, 0.05, 2.4, sd * (Wt / 2 - 0.25), 1.27, -2.6); box(body, P.rwGreen, 0.5, 0.05, 2.3, sd * (Wt / 2 - 0.25), 1.27, 2.25); }
  // cab: flat front, big windscreen, roof visor, grille and bumper, mirrors, steps
  const cz0 = -4.75, cz1 = -2.6;
  prism(body, P.rwGreen, [[cz0, 1.2], [cz0, 2.35], [cz0 + 0.15, 3.0], [cz1, 3.0], [cz1, 1.2]], Wt);
  box(body, P.glass, Wt - 0.3, 0.6, 0.04, 0, 2.62, cz0 + 0.07, -0.2);
  for (const sd of [-1, 1]) box(body, P.glass, 0.03, 0.55, 0.9, sd * (Wt / 2 + 0.005), 2.55, cz0 + 0.65);
  box(body, P.rwDark, Wt - 0.2, 0.08, 0.35, 0, 3.0, cz0 + 0.1);                                                          // sun visor
  box(body, P.rwDark, Wt - 0.4, 0.55, 0.05, 0, 1.75, cz0 - 0.02); for (let i = 0; i < 6; i++) box(body, P.black, Wt - 0.6, 0.04, 0.03, 0, 1.55 + i * 0.08, cz0 - 0.05);
  box(body, P.steel, Wt + 0.05, 0.25, 0.25, 0, 1.15, cz0 - 0.1);                                                        // bumper
  for (const sd of [-1, 1]) { box(body, P.stencil, 0.3, 0.14, 0.03, sd * 0.95, 1.38, cz0 - 0.02); box(body, P.black, 0.04, 0.35, 0.22, sd * (Wt / 2 + 0.25), 2.6, cz0 + 0.2); box(body, P.steel, 0.3, 0.03, 0.03, sd * (Wt / 2 + 0.12), 2.75, cz0 + 0.25); }
  for (const sd of [-1, 1]) for (let k = 0; k < 2; k++) box(body, P.steel, 0.3, 0.04, 0.25, sd * (Wt / 2 - 0.1), 1.0 + k * 0.32, cz0 + 1.6);
  // camouflage patches left from its old owners
  for (const [x, y, z, w, h, d] of [[1.28, 2.2, -4.1, 0.02, 0.45, 0.6], [-1.28, 2.5, -3.4, 0.02, 0.35, 0.8], [1.28, 1.8, -3.2, 0.02, 0.3, 0.5], [0.3, 3.01, -3.8, 0.9, 0.02, 0.5]]) box(body, P.rwSand, w, h, d, x, y, z);
  // RUNAWAY refit: sensor pod on the cab roof, IFF strips, the stencil over a scraped old number
  const pod = group(body, 0, 3.0, -3.7);
  box(pod, P.steel, 0.9, 0.08, 0.3, 0, 0.04, 0); cyl(pod, P.ceramic, 0.22, 0.22, 0.25, 0, 0.25, 0, 'y', 8);
  sphere(pod, P.ceramic, 0.25, 0, 0.42, 0, 10, 6); sphere(pod, P.lensDark, 0.11, 0, 0.45, -0.18, 8, 5);
  for (const sd of [-1, 1]) { const s = box(body, iff, 0.02, 0.06, 1.7, sd * (Wt / 2 + 0.01), 2.08, -3.7); s.userData.keep = true; }
  { const s = box(body, iff, Wt - 0.4, 0.05, 0.02, 0, 2.05, cz0 - 0.03); s.userData.keep = true; }
  for (const sd of [-1, 1]) { box(body, P.rwSand, 0.02, 0.35, 0.7, sd * (Wt / 2 + 0.008), 1.6, -3.7); for (const [dy, dz, h, d] of [[0.06, -0.2, 0.18, 0.04], [0.0, -0.05, 0.05, 0.22], [-0.06, 0.12, 0.18, 0.04], [0.08, 0.22, 0.04, 0.12]]) box(body, P.stencil, 0.02, h, d, sd * (Wt / 2 + 0.014), 1.6 + dy, -3.7 + dz); }
  // equipment body behind the cab, fuel tanks, generator, ladders, jacks
  box(body, P.rwGreen, Wt - 0.1, 1.5, 2.6, 0, 2.0, -1.0);
  for (const sd of [-1, 1]) { for (let i = 0; i < 2; i++) box(body, P.rwDark, 0.03, 1.1, 0.9, sd * (Wt / 2 - 0.03), 2.05, -1.65 + i * 1.1); box(body, P.steel, 0.12, 0.4, 0.06, sd * (Wt / 2 + 0.02), 2.0, -1.2); }
  for (let i = 0; i < 6; i++) box(body, P.black, 0.04, 0.6, 0.08, -Wt / 2 + 0.02, 2.0, -0.4 + i * 0.12 - 0.3);           // generator louvres
  for (const sd of [-1, 1]) { cyl(body, P.rwDark, 0.3, 0.3, 1.1, sd * 0.95, 1.05, -0.1, 'z', 10); box(body, P.rwDark, 0.5, 0.4, 0.9, sd * 0.95, 1.0, 0.9); }
  box(body, P.rwGreen, Wt - 0.1, 0.5, 4.0, 0, 1.45, 2.2);                                                                // rear platform for the combat module
  for (const sd of [-1, 1]) for (const z of [0.4, 3.8]) { cyl(body, P.steel, 0.07, 0.07, 0.6, sd * 1.1, 1.0, z, 'y', 6); cyl(body, P.steel, 0.2, 0.2, 0.06, sd * 1.1, 0.68, z, 'y', 8); }   // levelling jacks, stowed
  box(body, P.rwDark, 0.5, 0.05, 0.05, 0.9, 1.25, 4.3); for (let k = 0; k < 4; k++) box(body, P.steel, 0.45, 0.04, 0.04, 0.9, 0.45 + k * 0.22, 4.3);   // ladder
  for (const sd of [-1, 1]) box(body, P.red, 0.2, 0.08, 0.03, sd * 1.05, 1.4, 4.22);
  { const pnl = box(body, team, 1.0, 0.02, 0.8, 0, 2.76, -1.0); pnl.userData.keep = true; }
  } else {   // a deck pedestal: armoured drum, cable trunk, a RUNAWAY sensor box, IFF band, deck plate with bolts
    cyl(body, P.rwDark, 1.25, 1.4, 0.25, 0, 0.12, 0, 'y', 12); cyl(body, P.rwGreen, 0.95, 1.1, 0.9, 0, 0.7, 0, 'y', 12);
    for (let i = 0; i < 12; i++) { const a = i / 12 * Math.PI * 2; cyl(body, P.steel, 0.05, 0.05, 0.08, Math.cos(a) * 1.3, 0.27, Math.sin(a) * 1.3, 'y', 5); }
    box(body, P.rwDark, 0.35, 0.7, 0.4, 0, 0.55, 1.15); box(body, P.ceramic, 0.4, 0.3, 0.35, 0.85, 0.85, 0.5);
    { const s2 = cyl(body, iff, 1.11, 1.11, 0.05, 0, 1.0, 0, 'y', 12); s2.userData.keep = true; }
  }
  // combat module: rotating base, central body with the tracking radar face, a gun pair and a missile pack each side
  const yaw = group(g, 0, opts.mount ? 1.15 : 1.7, opts.mount ? 0 : 2.3); yaw.userData.part = true;
  cyl(yaw, P.rwDark, 1.0, 1.05, 0.3, 0, 0.15, 0, 'y', 14);
  box(yaw, P.rwGreen, 1.5, 1.4, 2.2, 0, 1.0, 0.2); box(yaw, P.rwDark, 1.3, 0.1, 1.9, 0, 1.75, 0.25);
  for (const sd of [-1, 1]) box(yaw, P.rwDark, 0.04, 0.8, 1.4, sd * 0.77, 1.0, 0.35);
  for (const sd of [-1, 1]) { const s = box(yaw, iff, 0.02, 0.05, 1.9, sd * 0.765, 1.55, 0.2); s.userData.keep = true; }
  // search radar: a flat panel on a short mast, spinning
  const radar = group(yaw, 0, 1.8, 0.7); radar.userData.part = true;
  cyl(radar, P.rwDark, 0.12, 0.15, 0.35, 0, 0.17, 0, 'y', 8);
  box(radar, P.rwGreen, 1.6, 0.85, 0.16, 0, 0.75, 0, -0.25); box(radar, P.black, 1.45, 0.7, 0.02, 0, 0.77, -0.09, -0.25);
  box(radar, P.ceramic, 0.25, 0.25, 0.25, 0.9, 0.45, 0.05);                                                             // RUNAWAY add-on: a ceramic sensor box on the mast
  const pitch = group(yaw, 0, 1.05, -0.4); pitch.userData.part = true;
  box(pitch, P.rwGreen, 1.2, 0.95, 0.5, 0, 0.0, -0.6); box(pitch, P.black, 1.0, 0.75, 0.04, 0, 0.0, -0.87);               // tracking radar face
  const dish = group(pitch, 0, 0, -0.9); dish.userData.part = true;                                                      // its antenna wobbles in track
  cyl(dish, P.ceramic, 0.3, 0.3, 0.08, 0, 0, 0, 'z', 10);
  cyl(pitch, P.rwDark, 0.16, 0.16, 3.0, 0, 0, 0, 'x', 10);
  const muzzles = [], flashes = [], cells = [];
  for (const sd of [-1, 1]) {
    // gun pair (twin 30 mm-style) low and outboard
    box(pitch, P.rwDark, 0.35, 0.4, 1.2, sd * 1.25, -0.35, 0.05);
    for (const dx of [-0.08, 0.08]) {
      const x = sd * 1.25 + dx; cyl(pitch, P.gun, 0.045, 0.05, 2.1, x, -0.33, -1.6, 'z', 6); cyl(pitch, P.black, 0.065, 0.06, 0.25, x, -0.33, -2.68, 'z', 7);
      muzzles.push(V(x, -0.33, -2.85)); flashes.push(flash(pitch, x, -0.33, -2.85, 0.6));
    }
    // missile pack: six tubes in a 2x3 block above the guns
    const px = sd * 1.25, py = 0.4;
    for (let r = 0; r < 2; r++) for (let c = 0; c < 3; c++) {
      const x = px + (c - 1) * 0.2, y = py + (r - 0.5) * 0.22;
      cyl(pitch, P.rwGreen, 0.095, 0.095, 2.6, x, y, -0.6, 'z', 8);
      const cover = new THREE.Mesh(new THREE.CircleGeometry(0.085, 8), lam(0x2c3324)); cover.rotation.y = Math.PI; cover.position.set(x, y, -1.91); pitch.add(cover);
      cells.push({ cover, pos: V(x, y, -2.0) });
    }
    box(pitch, P.rwDark, 0.7, 0.06, 2.4, px, py + 0.26, -0.6); box(pitch, P.rwDark, 0.7, 0.06, 2.4, px, py - 0.26, -0.6);
  }
  const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.09, 6, 4), lampMat(0xff2a1a)); lamp.position.set(0, 1.86, -0.6); yaw.add(lamp);
  return finish(g, { type: 'talon', yaw, pitch, spin: [], radar, dish, muzzles, cells, lamp, flashes, team, h: 3.9 });
}

// =========================================================================== RW-5 LANCE laser turret (RUNAWAY)
// Matte ceramic over dark composite, faceted and asymmetric: a tall plinth on three jointed claw legs, a wedge-shaped
// torso turning on a glowing bearing, the sensor head on its left, a stack of radiator fins on its back, and the long
// emitter carried on the right. Pale cyan seams brighten as it charges. About 3.5 m to the top of the fins.
function strut(p, m, a, b, w, h) {   // a box from point a to point b (in p's frame)
  const d = new THREE.Vector3(b[0] - a[0], b[1] - a[1], b[2] - a[2]), L = d.length();
  const o = new THREE.Mesh(new THREE.BoxGeometry(w, h, L), m);
  o.position.set((a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a[2] + b[2]) / 2); o.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), d.normalize()); p.add(o); return o;
}
export function buildLance(side = 2) {
  const g = new THREE.Group(), team = teamMat(side), base = group(g); base.userData.part = true;
  const glow = basic(0x6fe8ff), seam = (p, w, h, d, x, y, z, rx = 0, ry = 0, rz = 0) => { const s = box(p, glow, w, h, d, x, y, z, rx, ry, rz); s.userData.keep = true; return s; };
  // three jointed claw legs, not quite evenly spaced
  for (const [a, reach] of [[0.5, 2.6], [2.55, 2.4], [4.35, 2.7]]) {
    const leg = group(base); leg.rotation.y = a;
    strut(leg, P.composite, [0.55, 1.15, 0], [1.7, 1.45, 0], 0.32, 0.36);            // upper arm
    strut(leg, P.composite, [1.7, 1.45, 0], [reach, 0.18, 0], 0.26, 0.3);            // fore arm down to the foot
    strut(leg, P.ceramic, [0.6, 1.36, 0], [1.72, 1.66, 0], 0.4, 0.08);               // armour plate on top
    cyl(leg, P.ceramic, 0.2, 0.2, 0.44, 1.7, 1.45, 0, 'z', 6);                         // knee
    box(leg, P.composite, 0.75, 0.16, 0.6, reach + 0.1, 0.08, 0);                       // foot pad
    box(leg, P.ceramic, 0.4, 0.1, 0.5, reach + 0.05, 0.2, 0);
    seam(leg, 1.0, 0.03, 0.03, 1.15, 1.42, 0.2, 0, 0, 0.26);
  }
  cyl(base, P.composite, 0.7, 0.95, 1.55, 0, 0.78, 0, 'y', 6);
  cyl(base, P.ceramic, 0.82, 0.78, 0.22, 0, 1.45, 0, 'y', 6);
  cyl(base, P.ceramic, 0.86, 1.04, 0.5, 0, 0.32, 0, 'y', 6);                                                                                       // armoured skirt
  for (let i = 0; i < 3; i++) { const a = i / 3 * Math.PI * 2 + 1.2; seam(base, 0.04, 0.7, 0.04, Math.cos(a) * 0.86, 0.95, Math.sin(a) * 0.86); }
  { const s = cyl(base, glow, 0.74, 0.74, 0.05, 0, 1.6, 0, 'y', 6); s.userData.keep = true; }                                                       // the glowing bearing
  for (const [x, z] of [[0.45, 0.62], [-0.6, 0.3]]) box(base, P.composite, 0.25, 0.35, 0.2, x, 0.3, z);                                              // conduit boxes
  const yaw = group(g, 0, 1.62, 0); yaw.userData.part = true;
  // torso: a wedge, sharp chin forward (-z), with a darker lower band
  prism(yaw, P.ceramic, [[-1.55, 0.45], [-1.15, 1.1], [-0.3, 1.5], [1.0, 1.45], [1.4, 0.95], [1.35, 0.15], [-0.9, 0.05]], 1.5);
  prism(yaw, P.composite, [[-1.5, 0.4], [-1.32, 0.62], [1.37, 0.62], [1.34, 0.12], [-0.9, 0.02]], 1.6);
  prism(yaw, P.composite, [[-0.4, 1.5], [0.9, 1.45], [0.85, 1.62], [-0.2, 1.64]], 0.5, -0.15);                                                        // spine
  for (const z of [-0.7, 0.1, 0.8]) box(yaw, P.composite, 1.52, 0.03, 0.03, 0, 1.0, z);                                                              // panel lines
  for (const sd of [-1, 1]) seam(yaw, 0.03, 0.03, 2.4, sd * 0.81, 0.64, 0.05);
  seam(yaw, 1.2, 0.03, 0.03, 0, 1.18, -1.2, -0.65);
  { const pnl = box(yaw, team, 0.5, 0.02, 0.6, -0.4, 1.53, 0.4, 0, 0, 0.04); pnl.userData.keep = true; }
  // RW-5 stencil glyph on the left flank (machine marks, not letters)
  for (const [dy, dz, h, d] of [[0.1, -0.25, 0.25, 0.05], [0.1, -0.12, 0.05, 0.22], [0.0, 0.05, 0.25, 0.05], [0.18, 0.18, 0.05, 0.18], [0.0, 0.3, 0.12, 0.05]]) box(yaw, P.stencil, 0.02, h, d, -0.76, 0.95 + dy, dz);
  // sensor head on the left: angular, three lenses and a status point
  const sens = group(yaw, -0.95, 1.05, -0.75);
  prismZ(sens, P.composite, [[-0.28, -0.3], [0.2, -0.32], [0.3, 0.1], [0.05, 0.35], [-0.3, 0.25]], 0.75, 0);
  box(sens, P.ceramic, 0.6, 0.08, 0.8, 0, 0.36, 0.02);
  for (const [x, y, r] of [[-0.05, 0.08, 0.13], [0.12, -0.15, 0.08], [-0.17, -0.17, 0.06]]) cyl(sens, P.lensDark, r, r, 0.06, x, y, -0.39, 'z', 10);
  strut(yaw, P.composite, [-0.75, 1.0, -0.6], [-0.95, 1.05, -0.75], 0.18, 0.18);
  // radiator stack on the back: fins glow red after a shot
  const finM = basic(0x2a2d31), vents = [];
  box(yaw, P.composite, 1.2, 0.18, 0.9, 0, 1.52, 0.95);
  for (let i = 0; i < 7; i++) { const x = -0.54 + i * 0.18, f = box(yaw, finM, 0.05, 0.7, 0.85, x, 1.95, 0.95); f.userData.keep = true; vents.push(V(x, 2.35, 0.95)); }
  // emitter on the right: trunnion out of the torso, long faceted barrel, focusing head, lens
  const pitch = group(yaw, 1.05, 1.0, -0.45); pitch.userData.part = true;
  cyl(pitch, P.composite, 0.3, 0.3, 0.6, -0.25, 0, 0, 'x', 8);
  cyl(pitch, P.ceramic, 0.38, 0.38, 0.75, 0, 0, 0.35, 'z', 8);                                                                                       // breech / capacitor housing
  cyl(pitch, P.composite, 0.4, 0.34, 0.45, 0, 0, 0.95, 'z', 8);
  cyl(pitch, P.composite, 0.2, 0.25, 3.3, 0, 0, -1.65, 'z', 8);                                                                                      // tube
  for (const z of [-0.6, -1.25, -1.9, -2.55]) { cyl(pitch, P.ceramic, 0.29, 0.29, 0.32, 0, 0, z, 'z', 8); const s = cyl(pitch, glow, 0.27, 0.27, 0.05, 0, 0, z - 0.2, 'z', 8); s.userData.keep = true; }
  cyl(pitch, P.ceramic, 0.36, 0.26, 0.7, 0, 0, -3.5, 'z', 8);                                                                                       // focusing head
  cyl(pitch, P.composite, 0.37, 0.37, 0.12, 0, 0, -3.88, 'z', 8);
  box(pitch, P.composite, 0.1, 0.18, 2.6, 0.24, 0.17, -1.6);                                                                                          // conduit along the tube
  const lens = new THREE.Mesh(new THREE.CircleGeometry(0.27, 16), glow); lens.rotation.y = Math.PI; lens.position.set(0, 0, -3.95); pitch.add(lens);
  const lamp = new THREE.Mesh(new THREE.SphereGeometry(0.06, 6, 4), lampMat(0x6fe8ff)); lamp.position.set(-0.85, 1.48, -0.7); yaw.add(lamp);
  return finish(g, { type: 'lance', yaw, pitch, spin: [], radar: null, dish: null, muzzles: [V(0, 0, -4.0)], lens: V(0, 0, -4.0), vents, lamp, flashes: [], team, glow, finM, h: 4.0 }, { mudH: 0.6 });
}

export const BUILD = { vads: buildVADS, shilka: buildShilka, ciws: buildCIWS, sparrow: buildSparrow, talon: buildTalon, lance: buildLance,
  talonm: side => buildTalon(side, { mount: true }), lancem: side => buildLance(side),
  sa2: side => buildSA2Site(side, { teamMat: teamMat(side) }) };   // (ngc/look-sams)   // SEAWORLD: ship mounts (game level, bible section 3)
export function buildDefence(type, side) { const m = BUILD[type](side); m.userData.defType = type; return m; }
