// (ngc/look-sams) The S-75 Dvina / SA-2 GUIDELINE battery the RUNAWAY seized and kept (bible: enemy = futuristic +
// hardware brought back / seized), modelled from FM 100-2-3 (1991) and dated photographs (docs/ngc1980/reference/sams/
// SOURCES.md; dimension table in docs/ngc1980/findings/look-sams.md). Real metres; local frame +y up, front -z.
//
// The site (buildSA2Site) is ONE defence unit for brain.js (type 'sa2'): its contract groups are
//   yaw    the SNR-75 FAN SONG E antenna post turning on its trailer (azimuth of the whole antenna group)
//   pitch  the antenna group tilting in elevation (the eye brain.js checks line of sight from)
//   radar  the P-12 SPOON REST yagi array (search: turns all the time while the site is manned)
// plus the parts brain.js cannot know about, driven through the hooks below:
//   launchers  six SM-63 single-rail launchers in the FM's star round the FAN SONG (game: 30 m, real 60-100 m)
//   loader     the PR-11 transporter-loader (ZiL-157V + semitrailer with a reload round), drives to an empty rail
//   samReady(D) / samLaunch(D, f, outPos, outDir) / samAnimate(o, D, T, f, dt, t, env) / seatSite(terrainH)
// The rules (lock, salvo, reload cadence, turn rate, fuse) stay in brain.js + tune.js (DEF.sa2); this file only moves
// the parts so what the player sees is what the simulation does: the launcher that fires is the one that slewed onto
// the intercept, the round that flies is the one that left that rail, the rail stays empty until the loader comes.
import * as THREE from 'three';
import { paint, lam, basic, box, cyl, prism, sphere, group, bake } from './kit.js';

const D2R = Math.PI / 180;
const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const angDiff = (a, b) => { let d = (b - a) % (2 * Math.PI); if (d > Math.PI) d -= 2 * Math.PI; if (d < -Math.PI) d += 2 * Math.PI; return d; };

// ---- dimensions (m): one table, every builder below reads it. Sources: see the findings' dimension table.
export const SA2 = {
  // V-750 (FM 100-2-3: length 10.60 m, diameter 0.70 m, 2,300 kg, solid booster + liquid sustainer, 4 + 4 + 4 surfaces)
  MSL_L: 10.6, BODY_D: 0.50, BOOST_D: 0.65, BOOST_L: 2.75, INTER_L: 0.30, NOSE_L: 1.55,
  BOOST_FIN_SPAN: 2.56, WING_SPAN: 1.70, CANARD_SPAN: 0.86, AIL_SPAN: 1.22,
  // SM-63 launcher: cruciform base on four jacks, turntable, rail beam (game drawing from dated photos: INFERRED sizes)
  L_BASE: 6.6, L_PIVOT_Y: 2.05, L_RAIL: 6.0,   // L_RAIL: the beam forward of the trunnion
  // SNR-75 FAN SONG (F: trailer-mounted, FM 100-2-3 radar table): antenna cabin + two Lewis-scanner troughs + dish
  FS_AZ: [4.4, 1.5], FS_EL: [1.6, 4.4], FS_DISH: 1.8, FS_LORO: 1.9,
  // P-12 SPOON REST A (truck-mounted): two rows of six yagis on a mast (array ~8.6 m wide)
  SR_W: 8.6, SR_ROWS: 2, SR_COLS: 6, SR_YAGI: 2.6, SR_MAST: 3.0,
  // ZiL-157 6x6 (tractor of the PR-11 and the SPOON REST truck): 6.92 x 2.32 m, wheels 1.08 m
  TRUCK_L: 6.92, TRUCK_W: 2.32, WHEEL_D: 1.08,
  SITE_R: 30,   // game: launcher ring radius (real 60-100 m; the zone is compressed, bible section 3)
};

const P = {
  sov: paint(0x56603c), sovDark: paint(0x3d4529), sovLight: paint(0x6a7348), steel: paint(0x5a5d5e, 0.8), black: paint(0x151617, 0.3, { mud: 0 }),
  rubber: paint(0x1c1c1b, 0.4, { chip: 0 }), glass: paint(0x1c2a33, 0.1, { mud: 0, chip: 0 }), canvas: paint(0x5f5c3e, 0.8),
  mslWhite: paint(0xd9dbd2, 0.35, { mud: 0.1, chip: 0.2 }), mslGrey: paint(0xa8ada6, 0.5, { mud: 0.1 }), nozzle: paint(0x2a2826, 0.4, { mud: 0, chip: 0 }),
  red: paint(0x9a2a20, 0.4, { mud: 0 }), stencil: paint(0xd8d6c8, 0.2, { mud: 0.3, chip: 0 }), rust: paint(0x6a4a30, 1), rwSand: paint(0x8a7d5c),
  mesh: paint(0x6d7466, 0.6, { mud: 0.2 }),
};
const IFF = () => basic(0x7ff6ff);   // RUNAWAY cyan IFF strips (bible: seized hardware)

// =========================================================================== V-750 GUIDELINE missile
// Along -z, nose at z = -MSL_L / 2 ... built so its origin is the missile's middle; `booster` is a child group the
// flight visual (samfx.js) detaches at separation. Returns { group, booster, sustainer }.
export function buildGuideline({ baked = true } = {}) {
  const S = SA2, g = new THREE.Group(), sus = group(g), bst = group(g);
  sus.userData.part = true; bst.userData.part = true;
  const z0 = -S.MSL_L / 2;                                  // nose tip
  const zNoseEnd = z0 + S.NOSE_L, zSusEnd = z0 + S.MSL_L - S.BOOST_L - S.INTER_L, zBoost0 = zSusEnd + S.INTER_L, zEnd = z0 + S.MSL_L;
  const r = S.BODY_D / 2, rb = S.BOOST_D / 2;
  // nose: ogive (two cones) with the pitot-like fuse probe, then the body
  cyl(sus, P.mslWhite, r * 0.62, 0.0, S.NOSE_L * 0.55, 0, 0, z0 + S.NOSE_L * 0.275, 'z', 12);   // (cyl 'z': top radius at +z)
  cyl(sus, P.mslWhite, r, r * 0.62, S.NOSE_L * 0.45, 0, 0, z0 + S.NOSE_L * 0.775, 'z', 12);
  cyl(sus, P.steel, 0.012, 0.012, 0.45, 0, 0, z0 - 0.18, 'z', 4);
  cyl(sus, P.mslWhite, r, r, zSusEnd - zNoseEnd, 0, 0, (zNoseEnd + zSusEnd) / 2, 'z', 14);
  for (const z of [zNoseEnd + 0.9, zNoseEnd + 2.6, zNoseEnd + 4.4]) cyl(sus, P.mslGrey, r + 0.008, r + 0.008, 0.05, 0, 0, z, 'z', 14);   // section joints
  // radio command antennas (small blades) and the fuse windows near the nose
  for (let k = 0; k < 4; k++) { const a = k * Math.PI / 2 + Math.PI / 4; box(sus, P.mslGrey, 0.02, 0.12, 0.25, Math.cos(a) * (r + 0.05), Math.sin(a) * (r + 0.05), zNoseEnd + 0.4, 0, 0, a - Math.PI / 2); }
  // surfaces: four each, cropped deltas made as thin prisms rotated round the body (X form for the fixed sets)
  const fins = (p, mat, span, root, tip, zLE, sweep, rr, roll) => {
    const h = span / 2 - rr;
    for (let k = 0; k < 4; k++) {
      const a = roll + k * Math.PI / 2, f = group(p, 0, 0, 0); f.rotation.z = a;
      prism(f, mat, [[zLE, rr], [zLE + sweep, rr + h], [zLE + sweep + tip, rr + h], [zLE + root, rr]], 0.025);
    }
  };
  fins(sus, P.mslWhite, S.CANARD_SPAN, 0.42, 0.18, zNoseEnd - 0.15, 0.22, r, 0);                 // nose canards (+ form)
  fins(sus, P.mslWhite, S.WING_SPAN, 1.85, 0.55, zNoseEnd + 2.35, 1.15, r, Math.PI / 4);         // mid wings (X form)
  fins(sus, P.mslWhite, S.AIL_SPAN, 0.62, 0.32, zSusEnd - 0.75, 0.28, r, 0);                     // tail controls
  cyl(sus, P.nozzle, r * 0.55, r * 0.7, 0.18, 0, 0, zSusEnd + 0.05, 'z', 10);                     // sustainer nozzle (hidden by the booster until separation)
  // interstage + booster (solid motor, four big cropped-delta fins, nozzle cluster)
  cyl(bst, P.mslGrey, rb, r, S.INTER_L, 0, 0, zSusEnd + S.INTER_L / 2, 'z', 14);
  cyl(bst, P.mslGrey, rb, rb, S.BOOST_L, 0, 0, zBoost0 + S.BOOST_L / 2, 'z', 14);
  for (const z of [zBoost0 + 0.15, zEnd - 0.12]) cyl(bst, P.steel, rb + 0.012, rb + 0.012, 0.08, 0, 0, z, 'z', 14);
  fins(bst, P.mslGrey, S.BOOST_FIN_SPAN, 1.6, 0.75, zEnd - 1.72, 0.55, rb, Math.PI / 4);
  cyl(bst, P.nozzle, rb * 0.8, rb * 0.92, 0.12, 0, 0, zEnd + 0.04, 'z', 12);
  for (let k = 0; k < 4; k++) { const a = k * Math.PI / 2; cyl(bst, P.black, 0.07, 0.09, 0.06, Math.cos(a) * 0.14, Math.sin(a) * 0.14, zEnd + 0.12, 'z', 8); }
  box(sus, P.red, 0.04, 0.10, 0.6, r + 0.002, 0, zNoseEnd + 3.2);                                   // RUNAWAY: a red band stencil over the old number
  const out = { group: g, booster: bst, sustainer: sus, zTail: zEnd, zSusTail: zSusEnd };
  if (baked) bake(g, { seed: 75, mudH: 0.01 });
  return out;
}

// ---- small builders
function wheel(p, x, y, z, d = SA2.WHEEL_D, w = 0.32) {
  cyl(p, P.rubber, d / 2, d / 2, w, x, y, z, 'x', 14); cyl(p, P.sovDark, d * 0.28, d * 0.28, w + 0.02, x, y, z, 'x', 10);
  cyl(p, P.black, d * 0.12, d * 0.12, w + 0.06, x, y, z, 'x', 8);   // hub
}
// ZiL-157 6x6: cab forward of the body, front axle, tandem rear axles. Frame: front of the bumper at z = -L/2.
function zil157(p, mat = P.sov) {
  const L = SA2.TRUCK_L, W = SA2.TRUCK_W, z0 = -L / 2, wy = SA2.WHEEL_D / 2;
  for (const z of [z0 + 1.15, z0 + 1.15 + 3.665, z0 + 1.15 + 3.665 + 1.12]) for (const sd of [-1, 1]) wheel(p, sd * (W / 2 - 0.2), wy, z);
  for (const sd of [-1, 1]) box(p, P.sovDark, 0.14, 0.25, L - 0.6, sd * 0.45, wy + 0.25, 0.1);    // frame rails
  // bonnet, grille and the rounded wings, then the cab
  prism(p, mat, [[z0 + 0.15, wy + 0.45], [z0 + 0.15, wy + 1.15], [z0 + 1.6, wy + 1.25], [z0 + 1.6, wy + 0.45]], 1.2);
  box(p, P.sovDark, 1.0, 0.65, 0.05, 0, wy + 0.8, z0 + 0.13); for (let i = 0; i < 7; i++) box(p, P.black, 0.04, 0.55, 0.04, -0.36 + i * 0.12, wy + 0.8, z0 + 0.1);
  for (const sd of [-1, 1]) { prism(p, mat, [[z0 + 0.4, wy + 0.25], [z0 + 0.55, wy + 0.75], [z0 + 1.6, wy + 0.8], [z0 + 1.7, wy + 0.25]], 0.5, sd * (W / 2 - 0.25)); sphere(p, P.glass, 0.1, sd * 0.62, wy + 1.0, z0 + 0.14, 8, 6); }
  box(p, P.steel, W - 0.2, 0.18, 0.2, 0, wy + 0.3, z0 + 0.08);                                         // bumper
  const cz = z0 + 1.6;
  prism(p, mat, [[cz, wy + 0.45], [cz, wy + 1.95], [cz + 0.25, wy + 2.05], [cz + 1.55, wy + 2.05], [cz + 1.55, wy + 0.45]], W - 0.3);
  box(p, P.glass, W - 0.5, 0.5, 0.03, 0, wy + 1.68, cz - 0.01, -0.18);
  for (const sd of [-1, 1]) { box(p, P.glass, 0.03, 0.45, 0.6, sd * (W / 2 - 0.14), wy + 1.6, cz + 0.6); box(p, P.black, 0.04, 0.3, 0.18, sd * (W / 2 + 0.1), wy + 1.7, cz + 0.05); }
  return { bedZ0: cz + 1.6, bedY: wy + 0.55, z0 };
}
// a two-axle van trailer (FAN SONG antenna cabin base, command cabins): body w x h x l with a drawbar to the front
function vanTrailer(p, w, h, l, mat = P.sov) {
  const wy = 0.5;
  for (const z of [-l * 0.28, l * 0.28]) for (const sd of [-1, 1]) wheel(p, sd * (w / 2 - 0.25), wy, z, 1.0, 0.3);
  box(p, P.sovDark, w - 0.4, 0.2, l - 0.4, 0, wy + 0.45, 0);
  box(p, mat, w, h, l, 0, wy + 0.55 + h / 2, 0);
  box(p, P.sovDark, w + 0.04, 0.08, l + 0.04, 0, wy + 0.55 + h, 0);
  for (const sd of [-1, 1]) { box(p, P.sovDark, 0.03, h * 0.7, 0.9, sd * (w / 2 + 0.01), wy + 0.55 + h * 0.45, l * 0.3); box(p, P.steel, 0.04, 0.05, 0.12, sd * (w / 2 + 0.03), wy + 0.55 + h * 0.45, l * 0.3 - 0.35); }
  cyl(p, P.sovDark, 0.06, 0.06, 2.2, 0, wy + 0.4, -l / 2 - 1.0, 'z', 6);                            // drawbar
  for (const sd of [-1, 1]) for (const z of [-l / 2 + 0.3, l / 2 - 0.3]) cyl(p, P.steel, 0.06, 0.06, 0.9, sd * (w / 2 - 0.15), wy + 0.1, z, 'y', 6);   // levelling jacks, down
  return wy + 0.55 + h;   // roof height
}

// =========================================================================== SM-63 launcher
// From dated photographs (SOURCES.md: SM-63 at the Artillery Museum, St Petersburg, 2007 and 2016, public domain): a
// cruciform base on four jacks, a box-shaped turntable body (chamfered, ~4.6 x 2.3 x 1.3 m) carrying the elevating
// beam's trunnion at its rear top, the deep box-girder beam running forward from the trunnion UNDER the round (the
// round's booster overhangs behind the trunnion, its nose ~1.8 m past the beam's front), and the angled blast
// deflector on the ground behind. Returns { root, az, el, slot (the round's group), lamp, ... }. The beam points along
// the el frame's -z.
function buildSM63(parent, x, z, ry) {
  const S = SA2, root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  for (const a of [0, Math.PI / 2]) { const b = box(root, P.sovDark, 0.4, 0.3, S.L_BASE, 0, 0.18, 0); b.rotation.y = a + Math.PI / 4; }
  for (let k = 0; k < 4; k++) { const a = Math.PI / 4 + k * Math.PI / 2, rr = S.L_BASE / 2 - 0.2; cyl(root, P.steel, 0.09, 0.09, 0.45, Math.sin(a) * rr, 0.22, Math.cos(a) * rr, 'y', 6); cyl(root, P.sovDark, 0.32, 0.36, 0.08, Math.sin(a) * rr, 0.04, Math.cos(a) * rr, 'y', 10); }
  cyl(root, P.sovDark, 1.45, 1.55, 0.3, 0, 0.35, 0, 'y', 16);
  const az = group(root, 0, 0.5, 0); az.userData.part = true;
  // the turntable body: chamfered box with the side lockers and the drives
  prism(az, P.sov, [[-2.6, 0.05], [-2.25, 1.25], [1.65, 1.25], [2.0, 0.05]], 2.3);
  for (const sd of [-1, 1]) { for (let k = 0; k < 3; k++) box(az, P.sovDark, 0.03, 0.7, 1.05, sd * 1.16, 0.6, -1.6 + k * 1.25); box(az, P.sovLight, 0.5, 0.45, 0.8, sd * 1.35, 0.45, 1.2); }
  for (const sd of [-1, 1]) prism(az, P.sov, [[0.4, 1.2], [0.8, S.L_PIVOT_Y - 0.5 + 0.35], [1.6, S.L_PIVOT_Y - 0.5 + 0.35], [1.75, 1.2]], 0.2, sd * 0.55);   // trunnion cheeks
  cyl(az, P.sovDark, 0.16, 0.2, 1.7, 0, 1.0, -1.6, 'y', 8).rotation.x = -0.65;     // the elevating ram (static at mid stroke)
  // blast deflector: an angled plate on legs behind the body, under the booster
  { const d = group(az, 0, 0, 3.6); box(d, P.steel, 2.6, 0.06, 2.4, 0, 0.75, 0, -0.55); for (const sd of [-1, 1]) { box(d, P.sovDark, 0.1, 1.0, 0.1, sd * 1.1, 0.5, -0.9); box(d, P.sovDark, 0.1, 0.25, 0.1, sd * 1.1, 0.12, 0.9); } }
  box(az, P.rwSand, 0.3, 0.25, 0.3, 0.75, 1.38, -1.8);                               // RUNAWAY: a ceramic sensor box on the body
  const el = group(az, 0, S.L_PIVOT_Y - 0.5, 1.2); el.userData.part = true;
  // the beam: a deep box girder from just behind the trunnion to its front end, guide rail on top
  const zF = -S.L_RAIL, zR = 0.45;
  box(el, P.sov, 0.55, 0.7, zR - zF, 0, -0.1, (zF + zR) / 2);
  box(el, P.sovDark, 0.32, 0.08, zR - zF - 0.3, 0, 0.29, (zF + zR) / 2);
  for (let i = 0; i < 7; i++) box(el, P.sovDark, 0.57, 0.72, 0.05, 0, -0.1, zF + 0.4 + i * (zR - zF - 0.8) / 6);   // stiffeners
  cyl(el, P.steel, 0.12, 0.12, 1.5, 0, 0, 0, 'x', 10);                               // trunnion
  cyl(el, P.black, 0.04, 0.04, 2.4, 0.3, 0.1, -1.6, 'z', 6);                         // umbilical
  const lampM = basic(0xff2a1a), lamp = new THREE.Mesh(new THREE.SphereGeometry(0.07, 6, 4), lampM); lamp.position.set(-0.32, 0.3, zR - 0.1); el.add(lamp); lamp.visible = false;
  { const s = box(el, IFF(), 0.02, 0.05, (zR - zF) * 0.8, 0.285, 0.05, (zF + zR) / 2); s.userData.keep = true; }
  // the round rides on the guide rail: booster / sustainer joint over the trunnion
  const mslY = 0.33 + SA2.BOOST_D / 2 + 0.03, mslZ = -(SA2.MSL_L / 2 - SA2.BOOST_L - SA2.INTER_L);
  const slot = group(el, 0, mslY, mslZ);
  return { root, az, el, slot, lamp, mslY, mslZ, zR, zF };
}

// =========================================================================== SNR-75 FAN SONG E antenna post
// From two dated US DoD photographs (public domain: Somalia 1981-12, Egypt 1985-01; SOURCES.md): a four-wheel trailer
// with the turntable cabin, a lattice platform turning on it, and on the platform the antenna group that tilts in
// elevation: the wide horizontal (azimuth) Lewis-scanner trough, the tall vertical (elevation) trough at its left end
// reaching down past the platform, the two LORO dishes on top (Fan Song E, SNR-75M), and the round P-16 command
// uplink dish on an arm at the right end. The operators' cabins (UV vans) stand apart (buildCabin).
// Sizes scaled from the photographs on the 2.4 m trailer cabin (INFERRED, +-10 %).
function buildFanSong(parent, team) {
  const S = SA2, root = group(parent, 0, 0, 0); root.userData.part = true;
  const roof = vanTrailer(root, 2.4, 1.6, 4.4, P.sovDark);                          // the antenna post trailer and its cabin
  { const pnl = box(root, team, 0.9, 0.02, 0.6, 0, roof + 0.01, 1.2); pnl.userData.keep = true; }
  const yaw = group(root, 0, roof, 0); yaw.userData.part = true;
  cyl(yaw, P.steel, 1.2, 1.3, 0.3, 0, 0.15, 0, 'y', 16);
  // the lattice platform: two chords each side with diagonals, a deck grating, the handrail
  const px0 = -1.9, px1 = 3.0, py = 0.9;
  for (const z of [-0.9, 0.9]) { box(yaw, P.sov, px1 - px0, 0.1, 0.1, (px0 + px1) / 2, py, z); box(yaw, P.sov, px1 - px0, 0.08, 0.08, (px0 + px1) / 2, py - 0.6, z);
    for (let n = 0; n < 7; n++) { const x = px0 + n * (px1 - px0) / 6, d = box(yaw, P.sov, 0.06, 0.8, 0.06, x + 0.2, py - 0.3, z); d.rotation.z = (n % 2 ? 1 : -1) * 0.6; }
    box(yaw, P.steel, px1 - px0, 0.04, 0.04, (px0 + px1) / 2, py + 1.0, z * 1.05); for (let n = 0; n < 5; n++) box(yaw, P.steel, 0.04, 1.0, 0.04, px0 + 0.3 + n * 1.3, py + 0.5, z * 1.05); }
  box(yaw, P.mesh, px1 - px0, 0.04, 1.8, (px0 + px1) / 2, py + 0.05, 0);
  box(yaw, P.sovDark, 1.2, 0.9, 1.2, 0, 0.4, 0);                                     // the turning pedestal
  { const s1 = box(yaw, IFF(), 0.02, 0.06, 4.6, 0.3, py + 0.12, 0.95); s1.rotation.y = Math.PI / 2; s1.userData.keep = true; }
  // the antenna group, tilting on a trunnion across the platform
  const pitch = group(yaw, 0.2, py + 1.2, -0.2); pitch.userData.part = true;
  cyl(pitch, P.steel, 0.12, 0.12, 1.6, 0, 0, 0.3, 'z', 8);
  const trough = (p, w, h, x, y, z, vertical) => {   // a trough antenna facing -z: back, two walls, scanner housing behind, the slots
    const t = group(p, x, y, z); t.userData.part = true;
    const d = 0.9;
    box(t, P.sovLight, w, h, 0.08, 0, 0, d / 2);
    for (const sd of [-1, 1]) { if (vertical) box(t, P.sovLight, 0.08, h, d, sd * w / 2, 0, 0); else box(t, P.sovLight, w, 0.08, d, 0, sd * h / 2, 0); }
    if (vertical) { box(t, P.sovLight, w, 0.08, d, 0, h / 2, 0); box(t, P.sovLight, w, 0.08, d, 0, -h / 2, 0); for (let i = 0; i < 10; i++) box(t, P.mesh, w - 0.15, 0.03, d - 0.15, 0, -h / 2 + 0.3 + i * (h - 0.6) / 9, 0); box(t, P.sovDark, 0.5, h * 0.9, 0.35, 0, 0, d / 2 + 0.2); }
    else { for (const sd of [-1, 1]) box(t, P.sovLight, 0.08, h, d, sd * w / 2, 0, 0); for (let i = 0; i < 12; i++) box(t, P.mesh, 0.03, h - 0.15, d - 0.15, -w / 2 + 0.3 + i * (w - 0.6) / 11, 0, 0); box(t, P.sovDark, w * 0.9, 0.5, 0.35, 0, 0, d / 2 + 0.2); }
    for (let i = 0; i < 8; i++) cyl(t, P.steel, 0.025, 0.025, 0.02, vertical ? 0.3 : -w / 2 + 0.4 + i * (w - 0.8) / 7, vertical ? -h / 2 + 0.4 + i * (h - 0.8) / 7 : 0.3, d / 2 + 0.05, 'z', 5);   // rivets / bolts
    return t;
  };
  const azT = trough(pitch, S.FS_AZ[0], S.FS_AZ[1], 0.6, 0.15, 0, false);           // horizontal: azimuth
  const elT = trough(pitch, S.FS_EL[0], S.FS_EL[1], -S.FS_AZ[0] / 2 - 0.6, -0.6, 0.1, true);   // vertical: elevation, at the left end
  // the two LORO dishes on top of the azimuth trough (Fan Song E)
  const loro = (x) => { const l = group(pitch, x, S.FS_AZ[1] / 2 + 0.15 + S.FS_LORO / 2, 0.1); cyl(l, P.sovLight, S.FS_LORO / 2, S.FS_LORO / 2 * 0.8, 0.45, 0, 0, 0, 'z', 18); for (let k = 0; k < 6; k++) { const r = box(l, P.mesh, 0.05, S.FS_LORO * 0.48, 0.02, 0, 0, -0.24); r.rotation.z = k * Math.PI / 6; } cyl(l, P.sovDark, 0.15, 0.15, 0.5, 0, 0, 0.3, 'z', 8); };
  loro(-0.4); loro(1.6);
  // the P-16 command uplink dish on its arm at the right end
  cyl(pitch, P.steel, 0.07, 0.07, 1.8, S.FS_AZ[0] / 2 + 1.3, -0.25, 0.1, 'x', 6);
  const dish = group(pitch, S.FS_AZ[0] / 2 + 2.3, -0.25, -0.1); dish.userData.part = true;
  cyl(dish, P.sovLight, S.FS_DISH / 2, S.FS_DISH / 2 * 0.85, 0.3, 0, 0, 0, 'z', 18);
  for (let k = 0; k < 4; k++) { const r = box(dish, P.mesh, 0.05, S.FS_DISH * 0.95, 0.02, 0, 0, -0.16); r.rotation.z = k * Math.PI / 4; }
  cyl(dish, P.black, 0.06, 0.06, 0.6, 0, 0, -0.25, 'z', 6);
  const lampM = basic(0xff2a1a), lamp = new THREE.Mesh(new THREE.SphereGeometry(0.09, 6, 4), lampM); lamp.position.set(0, 1.0, 0.6); yaw.add(lamp);
  return { root, yaw, pitch, azT, elT, dish, lamp };
}

// =========================================================================== P-12 SPOON REST A on its ZiL-157
// From a museum photograph (P-12 on its ZiL-157, CC BY 2.0, SOURCES.md): an open slatted body with an arched canvas
// roof, a lattice mast at its rear, and on the mast a horizontal boom with six posts, each carrying an upper and a
// lower yagi (12 yagis) with corner-reflector frames behind. Array ~8.6 m wide.
function buildSpoonRest(parent, x, z, ry) {
  const S = SA2, root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  const t = zil157(root);
  const bodyL = S.TRUCK_L - (t.bedZ0 - t.z0) - 0.1, bz = t.bedZ0 + bodyL / 2, W = S.TRUCK_W;
  box(root, P.sovDark, W, 0.12, bodyL, 0, t.bedY + 0.06, bz);                                  // bed
  for (const sd of [-1, 1]) { for (let i = 0; i < 5; i++) box(root, P.sov, 0.05, 0.1, bodyL, sd * (W / 2 - 0.02), t.bedY + 0.3 + i * 0.28, bz); for (let i = 0; i < 6; i++) box(root, P.sovDark, 0.08, 1.6, 0.08, sd * (W / 2 - 0.02), t.bedY + 0.8, bz - bodyL / 2 + 0.1 + i * (bodyL - 0.2) / 5); }   // the slatted sides
  box(root, P.canvas, W + 0.06, 0.06, bodyL * 0.75, 0, t.bedY + 1.7, bz - bodyL * 0.12); box(root, P.canvas, W * 0.7, 0.2, bodyL * 0.75, 0, t.bedY + 1.8, bz - bodyL * 0.12);   // the arched roof
  // lattice mast at the rear of the body
  const mz = bz + bodyL / 2 - 0.7, top = t.bedY + 1.7 + S.SR_MAST;
  for (const [dx, dz] of [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]]) box(root, P.sovDark, 0.06, top - t.bedY, 0.06, dx, (top + t.bedY) / 2, mz + dz);
  for (let i = 0; i < 8; i++) { const y = t.bedY + 0.4 + i * (top - t.bedY - 0.5) / 7; box(root, P.sovDark, 0.55, 0.04, 0.04, 0, y, mz - 0.25); box(root, P.sovDark, 0.04, 0.04, 0.55, 0.25, y, mz); }
  const radar = group(root, 0, top, mz); radar.userData.part = true;
  cyl(radar, P.sovDark, 0.25, 0.25, 0.5, 0, 0.25, 0, 'y', 10);
  const Wa = S.SR_W, cols = S.SR_COLS;
  box(radar, P.sovDark, Wa, 0.14, 0.14, 0, 0.6, 0.35);                                           // the horizontal boom
  for (let c = 0; c < cols; c++) {
    const yx = -Wa / 2 + (c + 0.5) * Wa / cols;
    box(radar, P.sovDark, 0.06, 2.6, 0.06, yx, 0.6, 0.35);                                        // the post
    for (const yy of [-0.55, 1.75]) {
      cyl(radar, P.steel, 0.03, 0.03, S.SR_YAGI, yx, 0.6 + yy, 0.35 - S.SR_YAGI / 2, 'z', 5);    // yagi boom, pointing -z
      for (let e = 0; e < 7; e++) box(radar, P.steel, 0.95 - e * 0.05, 0.02, 0.02, yx, 0.6 + yy, 0.2 - e * S.SR_YAGI / 7);   // its elements
      for (const sd of [-1, 1]) { const f = group(radar, yx + sd * 0.12, 0.6 + yy, 0.42); f.rotation.y = sd * 0.9; for (const fy of [-0.4, 0.4]) box(f, P.steel, 0.02, 0.02, 0.5, 0, fy, 0.25 * 0); box(f, P.steel, 0.02, 0.82, 0.02, 0, 0, 0.25); }   // the corner-reflector frame (wire)
    }
  }
  return { root, radar };
}

// =========================================================================== PR-11 transporter-loader (ZiL-157V + semitrailer)
// One rigid body (the drive animation steers it as one; game simplification), front of the tractor at local -z. The
// reload round sits on the trailer's cradle: `slot` (same height convention as the launcher slot).
function buildPR11(parent) {
  const S = SA2, root = group(parent, 0, 0, 0); root.userData.part = true;
  const tr = group(root, 0, 0, -5.2);   // the tractor bakes into the loader's body (one rigid part)
  zil157(tr);
  // fifth wheel + semitrailer: a long frame on a single tandem bogie at the rear, the cradle arms
  const tY = 1.25, tz0 = -5.2 + 1.2, tL = 9.6;
  box(root, P.sovDark, 0.9, 0.25, tL, 0, tY, tz0 + tL / 2);
  for (const sd of [-1, 1]) box(root, P.sov, 0.18, 0.4, tL - 1.0, sd * 0.85, tY - 0.1, tz0 + tL / 2 + 0.3);
  for (const z of [tz0 + tL - 1.8, tz0 + tL - 0.75]) for (const sd of [-1, 1]) wheel(root, sd * 1.0, 0.54, z, 1.08, 0.36);
  for (const z of [tz0 + 1.5, tz0 + 4.5, tz0 + 7.6]) { box(root, P.sov, 1.5, 0.12, 0.25, 0, tY + 0.2, z); for (const sd of [-1, 1]) box(root, P.sov, 0.1, 0.55, 0.25, sd * 0.5, tY + 0.45, z); }   // cradles
  box(root, P.sovDark, 1.2, 0.5, 0.4, 0, tY + 0.35, tz0 + tL - 0.15);                                 // the loading rail stop at the rear
  { const s = box(root, IFF(), 0.02, 0.05, 6.0, 0.95, tY + 0.05, tz0 + 4.5); s.userData.keep = true; }
  const slot = group(root, 0, tY + 0.62, tz0 + tL / 2 + 0.1);
  return { root, slot, rearZ: tz0 + tL };
}

// a small command / power cabin (UV cabin on a two-axle trailer)
function buildCabin(parent, x, z, ry, l = 5.5) {
  const root = group(parent, x, 0, z); root.rotation.y = ry; root.userData.part = true;
  const roof = vanTrailer(root, 2.3, 2.1, l);
  box(root, P.steel, 0.8, 0.5, 0.6, 0.5, roof + 0.25, l * 0.2);                                         // A/C unit
  cyl(root, P.steel, 0.04, 0.04, 2.5, -0.9, roof + 1.25, -l * 0.35, 'y', 5);                            // whip
  return { root };
}

// =========================================================================== the site
// side: 2 (RUNAWAY) normally. Returns the unit Group with the brain.js contract (header).
export function buildSA2Site(side = 2, { teamMat = null } = {}) {
  const S = SA2, g = new THREE.Group();
  const team = teamMat || lam(side === 1 ? 0x33bbff : side === 2 ? 0xff3322 : 0xc8c8bc, { emissive: side === 2 ? 0x440a06 : 0x0a2a44 });
  const fan = buildFanSong(g, team);
  const spoon = buildSpoonRest(g, -15, 13, 0.9);
  const cabins = [buildCabin(g, 8.5, 6.5, -0.4), buildCabin(g, 9.5, -6, 0.3, 4.5)];   // command cabin (UK-ish) + diesel power
  // six launchers in a star, rails pointing outward at rest (FM 100-2-3: "six launchers arranged in a star formation")
  const launchers = /** @type {any[]} */ ([]);
  for (let k = 0; k < 6; k++) {
    const a = k * Math.PI / 3 + Math.PI / 6, x = Math.sin(a) * S.SITE_R, z = Math.cos(a) * S.SITE_R;
    const L = buildSM63(g, x, z, a + Math.PI);   // root faces outward (its -z points away from the centre)
    // sandbag / earth revetment ring (part of the launcher root)
    for (let i = 0; i < 26; i++) for (let r = 0; r < 2; r++) { const b = (i + r * 0.5) / 26 * Math.PI * 2; if (Math.abs(angDiff(b, 0)) < 0.5) continue; box(L.root, P.canvas, 1.15, 0.32, 0.6, Math.sin(b) * 5.3, 0.17 + r * 0.32, Math.cos(b) * 5.3, 0, b); }   // two courses of sandbags
    launchers.push({ ...L, k, rest: { az: 0, el: 22 * D2R }, az0: a + Math.PI, state: 'ready', azA: 0, elA: 22 * D2R, want: null, t: 0, slide: 0, ok: true });
  }
  const pr = /** @type {any} */ (buildPR11(g));
  pr.root.position.set(6, 0, 13); pr.root.rotation.y = Math.PI * 0.85;
  bake(g, { seed: 752, mudH: 0.9 });
  // the rounds: separate (unbaked groups hold baked missiles), one per launcher, one on the loader
  for (const L of launchers) { const m = buildGuideline(); L.slot.add(m.group); L.msl = m; }
  const pm = buildGuideline(); pr.slot.add(pm.group); pr.msl = pm;
  const ud = {
    type: 'sa2', yaw: fan.yaw, pitch: fan.pitch, spin: [], radar: spoon.radar, dish: fan.dish, muzzles: [], cells: [], lamp: fan.lamp, flashes: [], team, h: 4,
    launchers, loader: { ...pr, state: 'park', t: 0, tgt: null, home: new THREE.Vector3(6, 0, 13), homeYaw: Math.PI * 0.85, pos: new THREE.Vector3(6, 0, 13), yawA: Math.PI * 0.85, loaded: true }, fan, spoon, cabins,
  };
  g.userData = ud;
  installSiteLogic(g);
  // war.js killStruct / restoreStruct: a knocked-out battery stays as a wreck (the antennas down, the rounds gone, the
  // vehicles scorched dark) instead of vanishing
  const dark = new THREE.Color(0x5e5852);
  // test fixture: every rail loaded and ready, the loader home with a round (scenes that fast-forward an aircraft
  // without the war ticking, where the PR-11 cannot reload)
  ud.refill = () => {
    for (const L of launchers) { if (!L.ok) continue; if (!L.msl) { const m = buildGuideline(); L.slot.add(m.group); L.msl = m; } L.msl.group.position.set(0, 0, 0); L.state = 'ready'; L.azA = 0; L.elA = 22 * D2R; L.az.rotation.y = 0; L.el.rotation.x = L.elA; }
    const ld = ud.loader; if (!ld.msl) { const m = buildGuideline(); ld.slot.add(m.group); ld.msl = m; } ld.loaded = true; ld.state = 'park'; ld.path = null; ld.pos.copy(ld.home); ld.yawA = ld.homeYaw; ld.root.position.copy(ld.pos); ld.root.rotation.y = ld.yawA;
  };
  ud.setState = st => {
    const dead = st === 'destroyed'; ud.dead = dead;
    fan.pitch.rotation.x = dead ? -0.5 : 0.15; fan.yaw.rotation.z = dead ? 0.12 : 0; spoon.radar.rotation.z = dead ? 0.5 : 0;
    for (const L of launchers) { L.lamp.visible = false; if (L.msl) L.msl.group.visible = !dead; if (dead) { L.el.rotation.x = -0.05; L.az.rotation.z = 0.08; } }
    if (ud.loader.msl) ud.loader.msl.group.visible = !dead;
    g.traverse((/** @type {any} */ o) => { if (o.isMesh && o.name === 'baked' && o.material.color) { o.userData.base ||= o.material; if (dead) { o.userData.dmat ||= o.material.clone(); o.userData.dmat.color = dark; o.material = o.userData.dmat; } else o.material = o.userData.base; } });
  };
  return g;
}

// =========================================================================== the moving parts (driven from brain.js hooks)
const _v = new THREE.Vector3(), _w = new THREE.Vector3(), _q = new THREE.Quaternion(), _q2 = new THREE.Quaternion(), _e = new THREE.Euler();
function installSiteLogic(g) {
  const ud = g.userData, Ls = ud.launchers, ld = ud.loader;
  let H = null;   // terrain height fn (set by seatSite)
  const groundAt = (lx, lz) => { if (!H) return 0; _v.set(lx, 0, lz); g.localToWorld(_v); return H(_v.x, _v.z) - g.position.y; };
  // seat each vehicle on the ground under it (the site spans 70 m of island); a launcher over water or a cliff is not set up
  ud.seatSite = terrainH => {
    H = terrainH; g.updateMatrixWorld(true);
    for (const L of Ls) {
      const p = L.root.position, y = groundAt(p.x, p.z), wet = (y + g.position.y) < -0.2;   // terrainH is the raw height: under 0 is sea
      let slope = 0; for (const [dx, dz] of [[3, 0], [-3, 0], [0, 3], [0, -3]]) slope = Math.max(slope, Math.abs(groundAt(p.x + dx, p.z + dz) - y) / 3);
      L.ok = !wet && slope < 0.45; L.root.visible = L.ok; p.y = y - 0.05;
      if (!L.ok) { L.state = 'off'; }
    }
    for (const o of [ud.spoon.root, ...ud.cabins.map(c => c.root)]) { o.position.y = groundAt(o.position.x, o.position.z) - 0.05; }
    ud.fan.root.position.y = groundAt(0, 0) - 0.05;
    ld.pos.y = groundAt(ld.pos.x, ld.pos.z); ld.root.position.copy(ld.pos);
  };
  // the launcher frames' world aim -> its local az / el
  const aimLocal = (L, dir, out) => {
    L.root.getWorldQuaternion(_q).invert(); _w.copy(dir).applyQuaternion(_q);
    out.az = Math.atan2(-_w.x, -_w.z); out.el = Math.asin(clamp(_w.y, -1, 1)); return out;
  };
  ud.samReady = () => Ls.some(L => L.state === 'aim' && L.err < 0.12);
  // launch from the best-aimed rail: hands brain.js the world pose of the round leaving the rail, and the round itself
  ud.samLaunch = (D, f, outPos, outDir) => {
    let best = null;
    for (const L of Ls) if (L.state === 'aim' && (!best || L.err < best.err)) best = L;
    if (!best || best.err > 0.2) return null;
    return fireRail(best, outPos, outDir);
  };
  // (ngc/look-sams) a long-range shot handed in from outside brain.js (sr71play.js's SA-2 at the SR-71): the nearest
  // loaded rail is laid on the bearing at once (the battery had minutes of warning) and fires
  ud.samFireNow = (dirW, outPos, outDir) => {
    let best = null;
    for (const L of Ls) if (L.ok && L.msl && (L.state === 'ready' || L.state === 'aim')) { aimLocal(L, dirW, _o); const e = Math.abs(angDiff(L.azA, _o.az)); if (!best || e < best.e) best = { L, az: _o.az, el: clamp(_o.el + 0.35, 35 * D2R, 60 * D2R), e }; }
    if (!best) return null;
    const L = best.L; L.azA = best.az; L.elA = best.el; L.az.rotation.y = L.azA; L.el.rotation.x = L.elA; L.want = { az: L.azA, el: L.elA }; L.root.updateMatrixWorld(true);
    return fireRail(L, outPos, outDir);
  };
  function fireRail(best, outPos, outDir) {
    const m = best.msl; best.msl = null; best.state = 'fired'; best.t = 0;
    m.group.updateMatrixWorld(true); m.group.getWorldPosition(outPos);
    best.el.getWorldQuaternion(_q); outDir.set(0, 0, -1).applyQuaternion(_q);
    const wq = new THREE.Quaternion(); m.group.getWorldQuaternion(wq);
    m.group.parent.remove(m.group);
    best.lamp.visible = false;
    return { msl: m, quat: wq, rail: best, railTail: best.el.localToWorld(new THREE.Vector3(0, best.mslY, best.mslZ + SA2.MSL_L / 2)) };
  }
  // where the next round should be aimed: the lead point (game: fixed mean missile speed) with a loft
  const lead = (D, f, eyeW, out) => {
    const d = Math.hypot(f.p.x - eyeW.x, f.p.y - eyeW.y, f.p.z - eyeW.z), tgo = d / ((D.T.msl.speed + D.T.msl.speed0) * 0.5);
    out.set(f.p.x + f.v.x * tgo - eyeW.x, f.p.y + f.v.y * tgo - eyeW.y, f.p.z + f.v.z * tgo - eyeW.z);
    const hz = Math.hypot(out.x, out.z) || 1, el = Math.atan2(out.y, hz) + 8 * D2R;   // SA-2 launches lofted
    out.set(out.x / hz * Math.cos(el), Math.sin(el), out.z / hz * Math.cos(el)); return out;
  };
  const AZR = 0.35, ELR = 0.22, LOADPOS = { az: Math.PI, el: 0 };   // launcher drive rates, rad/s (game: a big launcher turns slowly)
  const _o = { az: 0, el: 0 }, _eye = new THREE.Vector3(), _ld = new THREE.Vector3();
  ud.samAnimate = (o, D, T, f, dt, t, env) => {
    // SPOON REST: turns while the site is up (6 rpm real); the FAN SONG troughs "nod" a little while searching
    ud.radar.rotation.y += dt * 0.63;
    const searching = !f;
    if (searching) { ud.fan.azT.rotation.x = Math.sin(t * 3.1) * 0.03; ud.fan.elT.rotation.y = Math.sin(t * 2.3) * 0.04; }
    else { ud.fan.azT.rotation.x *= 0.9; ud.fan.elT.rotation.y *= 0.9; }
    // launchers: the ready rails slew to the intercept while the lock builds (the crews follow the FAN SONG's data)
    const locking = f && D.los && D.lockT > T.lock * 0.35 && D.d < T.msl.range * 1.1;
    let wantAim = locking ? T.msl.salvo : 0;
    if (locking) { ud.pitch.getWorldPosition(_eye); lead(D, f, _eye, _ld); }
    for (const L of Ls) {
      if (!L.ok) continue;
      L.t += dt;
      if (L.state === 'ready' || L.state === 'aim') {
        if (wantAim > 0) { L.state = 'aim'; wantAim--; aimLocal(L, _ld, _o); L.want = { az: _o.az, el: clamp(_o.el, 10 * D2R, 60 * D2R) }; L.lamp.visible = (t * 3) % 1 < 0.5; }   // (the booster clears the ground up to ~60 deg)
        else { L.state = 'ready'; L.want = L.rest; L.lamp.visible = false; }
      } else if (L.state === 'fired') { L.want = L.t > 2.5 ? LOADPOS : null; if (L.t > 2.5 && Math.abs(L.elA) < 0.02 && Math.abs(angDiff(L.azA, Math.PI)) < 0.02) L.state = 'empty'; }
      else if (L.state === 'empty' || L.state === 'load') L.want = LOADPOS;   // (INFERRED) beam turned inward, level: the PR-11 backs up to its front
      if (L.want) { const da = angDiff(L.azA, L.want.az), de = L.want.el - L.elA; L.azA += clamp(da, -AZR * dt, AZR * dt); L.elA += clamp(de, -ELR * dt, ELR * dt); }
      L.az.rotation.y = L.azA; L.el.rotation.x = L.elA;
      L.err = L.want && L.state === 'aim' ? Math.abs(angDiff(L.azA, L.want.az)) * Math.cos(L.elA) + Math.abs(L.want.el - L.elA) : 9;
    }
    // the PR-11: one at a time, it drives to an empty rail, backs its round onto it, and goes back for the next
    loaderStep(dt);
  };
  // ---- the loader: park -> drive to stage point -> back up to the rail -> slide the round on -> drive back -> park
  const stageOf = (L, out, k) => { const a = L.az0; return out.set(L.root.position.x + Math.sin(a) * k, 0, L.root.position.z + Math.cos(a) * k); };   // k m inward of the launcher
  // the loader keeps to a ring road between the cabins (r 13 m) and the launchers, so it never drives through the FAN SONG
  const RING = 14.5;
  const ring = (a0, a1) => { const out = [], d = angDiff(a0, a1), n = Math.max(1, Math.ceil(Math.abs(d) / 0.35)); for (let i = 1; i <= n; i++) { const a = a0 + d * i / n; out.push(new THREE.Vector3(Math.sin(a) * RING, 0, Math.cos(a) * RING)); } return out; };
  const RELOAD_FETCH = 14;   // s at the park to fetch the next round from the store (game; real: 12 min per launcher)
  function loaderStep(dt) {
    ld.t += dt;
    const drive = (to, yawWant, speed, reverse) => {
      const dx = to.x - ld.pos.x, dz = to.z - ld.pos.z, d = Math.hypot(dx, dz);
      const hd = Math.atan2(-dx, -dz) + (reverse ? Math.PI : 0);
      const yw = d > 1.5 ? hd : yawWant;
      ld.yawA += clamp(angDiff(ld.yawA, yw), -0.6 * dt, 0.6 * dt);
      const step = Math.min(d, speed * dt); if (d > 1e-3) { ld.pos.x += dx / d * step; ld.pos.z += dz / d * step; }
      ld.pos.y = groundAt(ld.pos.x, ld.pos.z); ld.root.position.copy(ld.pos); ld.root.rotation.y = ld.yawA;
      return d < 0.3 && Math.abs(angDiff(ld.yawA, yawWant)) < 0.08;
    };
    if (ld.state === 'park') {
      if (!ld.loaded) { if (ld.t > RELOAD_FETCH) { ld.loaded = true; const m = buildGuideline(); ld.slot.add(m.group); ld.msl = m; } return; }
      const L = Ls.find(L => L.ok && L.state === 'empty'); if (!L) return;
      ld.tgt = L; L.state = 'load'; ld.state = 'out'; ld.t = 0; ld.path = ring(Math.atan2(ld.pos.x, ld.pos.z), Math.atan2(L.root.position.x, L.root.position.z));
    } else if (ld.state === 'out') {
      // the stage point inward of the launcher, facing the centre: the PR-11 then reverses its trailer to the rail tail
      const L = ld.tgt;
      if (ld.path.length) { const w = ld.path[0]; if (drive(w, Math.atan2(-(w.x - ld.pos.x), -(w.z - ld.pos.z)), 3.2, false) || Math.hypot(w.x - ld.pos.x, w.z - ld.pos.z) < 1.6) ld.path.shift(); }
      else if (drive(stageOf(L, _v, SA2.SITE_R - RING), L.az0 + Math.PI, 2.0, false)) { ld.state = 'back'; ld.t = 0; }
    } else if (ld.state === 'back') {
      const L = ld.tgt, s = stageOf(L, _v, -L.zF - 1.2 + 0.6 + 5.6);   // trailer tail 0.6 m off the beam's front (beam turned inward: the trunnion is 1.2 m outward of the centre)
      if (drive(s, L.az0 + Math.PI, 1.2, true)) { ld.state = 'slide'; ld.t = 0; L.slide = 0;
        // hand the round over: it moves from the trailer cradle to the rail
        const m = ld.msl; ld.msl = null; ld.loaded = false; m.group.parent.remove(m.group); L.slot.add(m.group); L.msl = m; }
    } else if (ld.state === 'slide') {
      const L = ld.tgt; L.slide = Math.min(1, ld.t / 5);
      L.msl.group.position.set(0, -(1 - L.slide) * 0.85, -(1 - L.slide) * 8.5);   // off the trailer, booster first, back along the beam onto the rail
      if (L.slide >= 1) { L.state = 'ready'; ld.state = 'home'; ld.t = 0; ld.path = null; }
    } else if (ld.state === 'home') {
      if (!ld.path) ld.path = ring(Math.atan2(ld.pos.x, ld.pos.z), Math.atan2(ld.home.x, ld.home.z));
      if (ld.path.length) { const w = ld.path[0]; if (drive(w, Math.atan2(-(w.x - ld.pos.x), -(w.z - ld.pos.z)), 3.2, false) || Math.hypot(w.x - ld.pos.x, w.z - ld.pos.z) < 1.6) ld.path.shift(); }
      else if (drive(ld.home, ld.homeYaw, 2.0, false)) { ld.state = 'park'; ld.t = 0; ld.path = null; }
    }
  }
}
