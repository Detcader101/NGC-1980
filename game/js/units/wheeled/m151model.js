// M151A2 MUTT exterior model: real dimensions (TM 9-2320-218-10: 133 x 64 x 71 in, 85 in wheelbase, 53 in track,
// 7.00-16 tyres), house style (flat-shaded Lambert, geometry details, vertex-colour dust and wear, stencils).
// Model frame = vehiclefm's: x right, y up, nose -z, origin on the ground in the middle of the wheelbase.
// Variants: { screen: 'up' | 'down', top: 'canvas' | 'off', mount: 'm60' | 'none', bumper: 'HQ 1-7 CAV' ..., number }
// API: buildM151Mesh(opts) -> { group, shell: [...], wheels: [...], animate(look, dt), setVariant(v), parts }
//   look = modelkit.lookFrom(sim) (wheel travel / steer / spin, controls); shell = parts hidden from the driver's eye
//   when a camera sits inside (none needed for an open jeep but the canvas top's rear window).
import * as THREE from 'three';
import { PAL, mat, glassMat, lampMat, box, cylX, cylY, cylZ, sphere, rod, tube, extrudeX, extrudeY, extrudeZ, mirrorX, builder, wheelMesh, decal, starTex, stencilTex, V } from './modelkit.js';
import { M151 } from './m151.js';
import { M151_TRACE } from './m151trace.js';

const WB = M151.dims.wheelbase, ZF = -WB / 2, ZR = WB / 2, XT = M151.dims.track / 2, R = 0.381;
// Body stations from the trace (tools/blueprint/m151a2/trace.config.json -> m151trace.js, metres, model frame):
// FRONT / REAR the fender lip and the rear panel (the body; the bumper sits 0.02 m ahead, the spare 0.25 m aft: the TM's
// 133 in overall length is bumper to spare), BELT the rear quarter's top, SILL the door opening's floor, ROCK the rocker's
// underside, FENDER the front fender shelf, HOOD the hood side edge, XS / XF / XH the half-widths of the tub sides, fender
// lips and hood (plan view and front photo), COWL the windscreen hinge line.
export const M151_DIMS = { ZF, ZR, XT, R, L: 3.01, W: 1.59, FRONT: -1.48, REAR: 1.545, BELT: 0.91, HOOD: 1.06, COWL: -0.46, FLOOR: 0.42, SILL: 0.435, ROCK: 0.34, FENDER: 0.865, XS: 0.775, XF: 0.795, XH: 0.615, BUMPER: -1.505 };
const TS = M151_TRACE.side, TOPL = TS.top, BOTL = TS.bottom[0];
// the traced side outline's height at z (top: the highest top line over z; bottom: the lowest bottom line)
const lineAt = (lines, z, pick) => { let v = null; for (const L of lines) for (let i = 1; i < L.length; i++) { const [z0, y0] = L[i - 1], [z1, y1] = L[i]; if (z < Math.min(z0, z1) || z > Math.max(z0, z1) || z0 === z1) continue; const y = y0 + (y1 - y0) * (z - z0) / (z1 - z0); v = v == null ? y : pick(v, y); } return v; };
const hoodTop = z => lineAt([TOPL[4]], z, Math.max) ?? 1.054;

export function buildM151Mesh(o = {}) {
  const opts = { screen: 'up', top: 'off', mount: 'm60', bumper: '1-7 CAV  HQ-4', number: 'USA 4D2961', ...o };
  const g = new THREE.Group(); g.name = 'm151';
  const od = mat(PAL.od), odD = mat(PAL.odDark), black = mat(PAL.black), steel = mat(PAL.steel), steelD = mat(PAL.steelDark), canvas = mat(PAL.canvas), canvasD = mat(PAL.canvasDark);
  const seatM = mat(PAL.seat), rubber = mat(PAL.rubber), tyreM = mat(PAL.tyreWall), rimM = mat(PAL.odDark), floorM = mat(0x3c4129);
  const glass = glassMat(), lampW = lampMat(PAL.lampW, 0.15), lampA = lampMat(PAL.lampA, 0.25), lampR = lampMat(PAL.lampR, 0.3), bo = mat(PAL.blackout);
  const B = builder({ dust: 0.55, mud: 0.45, grime: 0.3, yDust: 1.0, yMud: 0.5 });
  const TLB = builder({ dust: 0.4, mud: 0.2, grime: 0.3, yDust: 1.0, yMud: 0.5 });   // pioneer tools, antenna base
  const FB = builder({ dust: 0.5, mud: 0.5, grime: 0.4, yDust: 1.0, yMud: 0.6 });   // towing fittings (protrusions the trace leaves out)
  const WB = builder({ dust: 0.7, mud: 0.8, grime: 0.5, yDust: 1.0, yMud: 0.6 });   // wheel wells (seen through the arches)
  const SEB = builder({ dust: 0.3, mud: 0.1, grime: 0.3, yDust: 1.0, yMud: 0.5 }), UB = builder({ dust: 0.6, mud: 0.7, grime: 0.5, yDust: 1.0, yMud: 0.6 });
  const D = M151_DIMS;
  const P = ([z, y]) => [z, y];

  // ------------------------------------------------------------------ the outer side panels (traced profile, one stamping per side)
  // belt -> door opening's rear edge -> sill -> door post -> cowl side (down to the fender) -> front arch's rear edge ->
  // rocker -> rear arch -> rear panel's lower corner (all traced except the cowl side's diagonal, read off the same photo)
  // (the bottom line from the front arch's top corner back to the rear panel, in its traced order reversed)
  const iArch = BOTL.findIndex(p => p[0] < -0.9 && p[1] > 0.8);
  const back = BOTL.slice(1, iArch + 1).reverse();   // from (-0.929, 0.837) aft to the rear panel's lower corner
  const outline = [...TOPL[0], TOPL[1][1], TOPL[2][1], TOPL[3][1], [-0.472, 1.005], [-0.828, 0.842], ...back.map(P)];
  const sideGeo = extrudeX(outline, D.XS - 0.025, D.XS);
  B.add(sideGeo, od); B.add(mirrorX(sideGeo), od);
  for (const s of [-1, 1]) {
    // rolled bead along the belt and down the opening's rear edge (the M151's rolled tub edge), the rocker's lower lip
    B.add(tube([[s * D.XS, TOPL[0][0][1] - 0.005, TOPL[0][0][0] - 0.02], [s * D.XS, TOPL[0][1][1], TOPL[0][1][0]], [s * D.XS, TOPL[1][1][1] + 0.01, TOPL[1][1][0] - 0.02]], 0.016, 10, 5), od);
    B.add(tube([[s * D.XS, D.SILL, 0.34], [s * D.XS, D.SILL - 0.004, -0.46]], 0.014, 4, 5), od);
    B.add(box(0.03, 0.022, 0.92, s * (D.XS - 0.005), D.ROCK + 0.006, -0.08), odD);
    // arch lips: the rear arch's flat top and front edge, the front arch's rear edge (pressed flanges)
    const rearArch = BOTL.slice(2, 7).reverse(), lips = [...rearArch.slice(1).map((p, k) => [rearArch[k], p]), [BOTL[iArch], BOTL[iArch - 1]]];
    for (const [a, b] of lips) B.add(rod([s * (D.XS + 0.004), a[1], a[0]], [s * (D.XS + 0.004), b[1], b[0]], 0.022), odD);
    // body side reinforcement ridges (two pressed beads on the rear quarter, one along the sill: the photo's highlights)
    B.add(box(0.008, 0.02, 0.26, s * (D.XS + 0.003), 0.72, 1.40), od);   // (aft of the rear arch)
    B.add(box(0.008, 0.016, 0.8, s * (D.XS + 0.003), 0.39, -0.08), od);
  }
  // inner skins of the tub sides (so the opening shows a double wall, not a sheet edge) and the rear wheelhouses
  for (const s of [-1, 1]) {
    // (cut at the rear arch like the outer panel: through the arch you see the wheelhouse, not a skin)
    B.add(extrudeX([[1.53, D.BELT - 0.02], [TOPL[0][1][0] + 0.03, TOPL[0][1][1] - 0.02], [TOPL[1][1][0] + 0.03, TOPL[1][1][1]], [TOPL[1][1][0] + 0.03, D.FLOOR], [BOTL[6][0], D.FLOOR], ...BOTL.slice(2, 7).reverse(), [1.53, BOTL[2][1]]], s > 0 ? D.XS - 0.06 : -D.XS + 0.035, s > 0 ? D.XS - 0.035 : -D.XS + 0.06), od);
    WB.add(box(0.22, 0.42, 0.62, s * (D.XS - 0.17), D.FLOOR + 0.21, ZR + 0.02), od);   // wheelhouse (rear seat support)
  }
  // ------------------------------------------------------------------ front fenders (flat shelves with a turned-down lip, curled down at the front)
  const fend = [[-0.93, D.FENDER], [-1.42, D.FENDER], [-1.465, 0.84], [-1.484, 0.70], [-1.456, 0.759], [-1.381, 0.82], [-0.929, 0.837]];
  for (const s of [-1, 1]) {
    B.add(extrudeX(fend, s > 0 ? D.XH - 0.02 : -D.XF, s > 0 ? D.XF : -D.XH + 0.02), od);
    B.add(tube([[s * D.XF, D.FENDER - 0.012, -0.93], [s * D.XF, D.FENDER - 0.006, -1.38], [s * D.XF, 0.83, -1.466], [s * D.XF, 0.72, -1.484]], 0.013, 10, 5), od);   // rolled lip
    // fender inner apron (the wheel well's inner wall, between the fender and the engine bay)
    WB.add(box(0.03, 0.42, 0.62, s * (D.XH - 0.04), 0.66, ZF - 0.04), odD);
  }
  // ------------------------------------------------------------------ hood: flat top with a 2 cm crown, vertical sides down to the fenders; its edge follows the traced line
  {
    const sec = [[-D.XH, D.FENDER - 0.05], [-D.XH, 1.045], [-D.XH + 0.03, 1.06], [0, 1.072], [D.XH - 0.03, 1.06], [D.XH, 1.045], [D.XH, D.FENDER - 0.05]];   // (sides down under the fender shelf: no gap to the side panel)
    const hz0 = -1.395, hz1 = -0.53, hood = extrudeZ(sec, hz0, hz1), p = hood.attributes.position;
    for (let i = 0; i < p.count; i++) { const y = p.getY(i); if (y > 0.95) p.setY(i, y - 1.045 + hoodTop(p.getZ(i))); }
    hood.computeVertexNormals(); B.add(hood, od);
    // the hood's front edge rounds down to the grille (traced: 1.054 at z -1.386 to 0.986 at -1.46)
    B.add(extrudeX([[-1.386, 1.054], [-1.427, 1.028], [-1.46, 0.986], [-1.46, D.FENDER], [-1.386, D.FENDER]], -D.XH, D.XH), od);
    for (const x of [-0.36, 0, 0.36]) B.add(box(0.05, 0.008, 0.72, x, hoodTop(-0.96) + 0.016 - Math.abs(x) * 0.02, -0.96), od);   // pressed ribs
    for (const s of [-1, 1]) {
      B.add(rod([s * (D.XH + 0.005), 1.04, -1.24], [s * (D.XH + 0.005), 0.92, -1.25], 0.022), steelD);   // hood hold-down latches on the sides
      B.add(box(0.07, 0.025, 0.05, s * 0.5, hoodTop(-0.56) + 0.01, -0.56), steelD);                       // hinges at the cowl
    }
  }
  // ------------------------------------------------------------------ cowl (scuttle) and firewall
  B.add(extrudeX([[-0.41, 0.98], [-0.548, 1.054], [-0.548, 0.9], [-0.41, 0.9]], -D.XS, D.XS), od);
  B.add(box(2 * D.XS - 0.06, 0.6, 0.03, 0, 0.72, -0.44), od);              // firewall / dash panel
  B.add(box(2 * D.XS - 0.06, 0.04, 0.09, 0, 0.97, -0.455), od);            // dash top lip (the panel hangs under it), behind the door post's line
  // ------------------------------------------------------------------ grille panel: the A2's 7 horizontal slots between the sealed beams (front photo)
  const FZ = -1.435;   // the grille panel's face at -1.46 (traced)
  B.add(extrudeZ([[-0.60, 0.99], [0.60, 0.99], [0.60, 0.80], [0.49, 0.736], [0.45, 0.62], [-0.45, 0.62], [-0.49, 0.736], [-0.60, 0.80]], FZ - 0.025, FZ), od);
  for (let i = 0; i < 7; i++) B.add(box(0.50, 0.022, 0.03, 0, 0.925 - i * 0.04, FZ - 0.018), black);
  for (let i = 0; i < 8; i++) B.add(box(0.52, 0.012, 0.035, 0, 0.945 - i * 0.04, FZ - 0.026), od);   // the slots' louvre lips
  for (const s of [-1, 1]) {
    const hx = s * 0.378, hy = 0.88;
    B.add(cylZ(0.112, 0.05, hx, hy, FZ - 0.02, 18), steelD);              // sealed-beam bucket
    B.add(cylZ(0.088, 0.02, hx, hy, FZ - 0.045, 18), lampW);
    B.add(new THREE.TorusGeometry(0.105, 0.012, 5, 18).translate(hx, hy, FZ - 0.05), od);   // bezel ring
    B.add(tube([[hx - 0.11, hy + 0.1, FZ - 0.05], [hx, hy + 0.14, FZ - 0.08], [hx + 0.11, hy + 0.1, FZ - 0.05]], 0.012, 8, 5), steelD);   // headlamp guard
    // A2 combination lamps (service turn / blackout marker) on the fender tops' front corners
    B.add(box(0.13, 0.10, 0.12, s * 0.70, D.FENDER + 0.05, -1.39), steelD);
    B.add(box(0.105, 0.06, 0.01, s * 0.70, D.FENDER + 0.055, -1.452), lampA);
    // fender front faces, closing the curl down to the bumper
    B.add(box(0.19, 0.16, 0.03, s * 0.70, 0.62, -1.47), od);
  }
  B.add(box(0.07, 0.06, 0.05, -0.30, 0.955, FZ - 0.04), bo);             // blackout drive lamp (left, over the grille)
  // ------------------------------------------------------------------ front bumper (channel, lifting shackles, unit marking) and tow eyes
  B.add(box(1.16, 0.15, 0.10, 0, 0.555, D.BUMPER + 0.05), odD);
  B.add(box(1.16, 0.02, 0.10, 0, 0.635, D.BUMPER + 0.055), od);
  for (const s of [-1, 1]) { B.add(new THREE.TorusGeometry(0.04, 0.012, 5, 10).rotateY(Math.PI / 2).translate(s * 0.18, 0.52, D.BUMPER - 0.03), steelD); B.add(box(0.05, 0.1, 0.1, s * 0.18, 0.55, D.BUMPER), steelD); }
  // ------------------------------------------------------------------ rear panel, floor, tunnel
  B.add(box(2 * D.XS, 0.27, 0.03, 0, 0.785, D.REAR - 0.015), od);
  SEB.add(box(2 * D.XS - 0.05, 0.03, 1.98, 0, D.FLOOR, 0.53), floorM);
  SEB.add(extrudeX([[-0.46, D.FLOOR], [-0.46, D.FLOOR + 0.18], [0.2, D.FLOOR + 0.12], [0.9, D.FLOOR + 0.06], [0.9, D.FLOOR]], -0.13, 0.13), floorM);   // propshaft tunnel
  for (const s of [-1, 1]) {
    // combination tail lamps (service + blackout) low on the rear panel's corners, reflectors, bumperettes, grab handles
    B.add(box(0.13, 0.10, 0.06, s * 0.64, 0.76, D.REAR + 0.02), steelD);
    B.add(box(0.05, 0.05, 0.01, s * 0.67, 0.77, D.REAR + 0.052), lampR);
    B.add(box(0.04, 0.05, 0.01, s * 0.61, 0.77, D.REAR + 0.052), bo);
    FB.add(box(0.26, 0.11, 0.10, s * 0.6, 0.6, D.REAR + 0.04), odD);   // bumperettes
    B.add(tube([[s * D.XS, 0.85, 1.25], [s * (D.XS + 0.035), 0.85, 1.3], [s * (D.XS + 0.035), 0.85, 1.45], [s * D.XS, 0.85, 1.5]], 0.012, 8, 5), steelD);
  }
  FB.add(box(0.2, 0.16, 0.04, 0, 0.58, D.REAR + 0.03), steelD);            // pintle plate and hook
  FB.add(new THREE.TorusGeometry(0.05, 0.016, 6, 12, Math.PI * 1.5).rotateY(Math.PI / 2).translate(0, 0.55, D.REAR + 0.1), steelD);
  // spare wheel on the rear panel's right, the 5-gal can on its bracket at the left
  const spare = wheelMesh({ r: R, w: 0.18, rim: 'mil', tread: 'ndt', studs: 5 }, 1, tyreM, rimM);
  spare.rotation.y = Math.PI / 2; spare.position.set(0.40, 0.80, D.REAR + 0.13); spare.name = 'spare'; g.add(spare);
  B.add(box(0.12, 0.10, 0.10, 0.40, 0.80, D.REAR + 0.05), steelD);
  const can = new THREE.Group(); can.name = 'spareCan'; g.add(can);
  const CB = builder({ dust: 0.4, mud: 0.2, yDust: 1.0, yMud: 0.5 });
  CB.add(box(0.345, 0.47, 0.165, -0.46, 0.84, D.REAR + 0.11), od); CB.add(box(0.03, 0.06, 0.12, -0.46, 1.1, D.REAR + 0.11), od);
  CB.add(box(0.2, 0.03, 0.2, -0.46, 0.6, D.REAR + 0.11), steelD); CB.add(rod([-0.56, 1.0, D.REAR + 0.2], [-0.36, 1.0, D.REAR + 0.2], 0.02), steelD);
  CB.build(can, 'spareCan');
  // ------------------------------------------------------------------ seats: two front buckets (canvas on steel frames), rear bench on the wheelhouses
  for (const s of [-1, 1]) {
    const sx = s * 0.36;
    SEB.add(box(0.46, 0.08, 0.44, sx, 0.62, 0.05), seatM);
    SEB.add(box(0.44, 0.10, 0.06, sx, 0.66, 0.29), seatM);
    SEB.add(box(0.46, 0.50, 0.08, sx, 0.90, 0.33, -0.18), seatM);
    SEB.add(box(0.36, 0.17, 0.36, sx, D.FLOOR + 0.1, 0.05), steelD);
  }
  SEB.add(box(1.0, 0.09, 0.40, 0, 0.66, 1.05), seatM);
  SEB.add(box(1.0, 0.36, 0.07, 0, 0.88, 1.32, -0.12), seatM);
  SEB.build(g, 'm151Seats');   // (the seats, the floor and the tunnel: the cabin seen through the openings)
  // ------------------------------------------------------------------ underside: no frame (unitised body), visible running gear
  for (const s of [-1, 1]) {
    UB.add(box(0.12, 0.30, 0.18, s * 0.42, 0.62, ZF), odD);              // front spring towers
    UB.add(box(0.06, 0.08, 2.4, s * 0.5, D.ROCK + 0.04, 0.1), odD);      // longitudinal sill members
  }
  UB.add(box(0.30, 0.20, 0.25, 0, 0.36, ZF), steelD);
  UB.add(box(0.30, 0.20, 0.25, 0, 0.36, ZR), steelD);
  UB.add(rod([0, 0.38, ZF + 0.15], [0, 0.40, ZR - 0.15], 0.06, 8), steelD);
  UB.add(cylZ(0.04, 1.6, 0.35, 0.33, 0.2, 8), steelD);
  UB.add(box(0.16, 0.12, 0.42, 0.35, 0.33, 0.95), steelD);
  UB.add(box(1.2, 0.03, 2.6, 0, D.ROCK + 0.04, 0.05), odD);              // the floor pan's underside
  UB.build(g, 'm151Under');
  // ------------------------------------------------------------------ pioneer tools and antenna base (radio variants)
  TLB.add(box(0.03, 0.06, 0.9, D.XS + 0.03, 0.66, 1.0), mat(PAL.wood));    // axe on the right rear quarter
  TLB.add(box(0.02, 0.14, 0.12, D.XS + 0.035, 0.66, 0.5), steelD);
  TLB.add(cylY(0.05, 0.10, -0.70, D.BELT + 0.05, 1.42, 8), steelD);        // antenna mount (left rear)
  TLB.build(g, 'm151Tools');
  const whip = new THREE.Mesh(tube([[-0.70, D.BELT + 0.1, 1.42], [-0.70, 1.8, 1.3], [-0.66, 2.15, 0.8], [-0.6, 2.1, 0.0]], 0.006, 12, 4), steelD); whip.name = 'antenna'; g.add(whip);
  // ------------------------------------------------------------------ markings (AR 750-58 / TB 43-0209 era: hood star, bumper codes, registration on the hood sides)
  const star = decal(starTex(false), 0.56, 0.56); star.rotation.x = -Math.PI / 2 + 0.01; star.position.set(0, hoodTop(-1.0) + 0.03, -1.0); star.name = 'decalStar'; g.add(star);
  for (const k of [0, 1]) {
    const d = decal(stencilTex(opts.bumper.split('  ')[k] || ''), 0.42, 0.08); d.position.set(k ? 0.33 : -0.33, 0.56, D.BUMPER - 0.003); d.rotation.y = Math.PI; g.add(d);
  }
  for (const s of [-1, 1]) {
    const d = decal(stencilTex('U.S. ARMY'), 0.40, 0.075); d.position.set(s * (D.XH + 0.003), 1.0, -1.0); d.rotation.y = s * Math.PI / 2; g.add(d);
    const n = decal(stencilTex(opts.number), 0.50, 0.085); n.position.set(s * (D.XH + 0.003), 0.92, -1.0); n.rotation.y = s * Math.PI / 2; g.add(n);
    const st = decal(starTex(false), 0.22, 0.22); st.position.set(s * (D.XS + 0.003), 0.74, 1.30); st.rotation.y = s * Math.PI / 2; g.add(st);   // stars on the rear quarters
  }
  const rearNum = decal(stencilTex(opts.bumper.replace('  ', '   ')), 0.6, 0.075); rearNum.position.set(0, 0.70, D.REAR + 0.002); g.add(rearNum);
  B.build(g, 'm151Body');
  WB.build(g, 'm151Wells'); FB.build(g, 'm151Hitch');

  // ------------------------------------------------------------------ windscreen (folds forward onto the hood)
  const screen = new THREE.Group(); screen.name = 'windscreen'; screen.position.set(0, 1.055, D.COWL + 0.01); g.add(screen);
  const SB = builder({ dust: 0.4, mud: 0, yDust: 99 });
  const sw = 1.40, sh = 0.58;   // frame top ~1.65 m with the rake (side photo: the windscreen's top edge at the top's front, 1.63-1.67 m)
  SB.add(box(sw, 0.035, 0.035, 0, 0.02, 0), od); SB.add(box(sw, 0.035, 0.035, 0, sh, 0), od);
  for (const x of [-sw / 2, 0, sw / 2]) SB.add(box(0.035, sh, 0.035, x, sh / 2, 0), od);
  SB.add(box(0.05, 0.03, 0.05, -sw / 2 - 0.02, sh * 0.7, 0), steelD);   // mirror arm
  const mirrorG = box(0.16, 0.11, 0.02, -sw / 2 - 0.13, sh * 0.72, 0.02); SB.add(mirrorG, steelD);
  for (const x of [-0.36, 0.36]) SB.add(rod([x, sh - 0.02, -0.02], [x + 0.18, sh - 0.3, -0.03], 0.01), black);   // wipers hang from the top
  SB.build(screen, 'screenFrame', false);
  const glassM = new THREE.Mesh(new THREE.PlaneGeometry(sw - 0.04, sh - 0.04), glass); glassM.position.set(0, sh / 2 + 0.01, 0); screen.add(glassM);
  for (const x of [-sw / 2 + 0.05, sw / 2 - 0.05]) { const c = new THREE.Mesh(box(0.03, 0.05, 0.04), steelD); c.position.set(x, 0.0, -0.03); screen.add(c); }

  // ------------------------------------------------------------------ canvas top on bows (variant)
  const top = new THREE.Group(); top.name = 'top'; g.add(top);
  const TB = builder({ dust: 0.35, mud: 0, yDust: 99, grime: 0.4 });
  // profile from the side photo (near-side edges): roof edge 1.70 m, crown 1.79 m (TM: 71 in overall), the rear bow over
  // the rear seat at z 1.32 and the rear curtain sloping down to the rear panel's top
  const yT = 1.79, bows = [[0.30, yT], [1.32, yT - 0.02]];
  for (const [z, y] of bows) TB.add(tube([[-0.77, D.BELT, z], [-0.77, y - 0.09, z], [-0.68, y, z], [0.68, y, z], [0.77, y - 0.09, z], [0.77, D.BELT, z]], 0.014, 16, 5), steelD);
  // the canvas: roof panel and the sides down to the beltline (rear quarters), rear curtain with a window
  TB.add(extrudeX([[-0.40, 1.665], [0.3, yT], [1.33, yT - 0.02], [1.33, yT - 0.05], [0.3, yT - 0.03], [-0.40, 1.635]], -0.795, 0.795), canvas);
  for (const s of [-1, 1]) TB.add(extrudeX([[0.30, 1.71], [1.32, 1.71], [1.515, D.BELT + 0.02], [0.69, D.BELT + 0.02], [0.30, 1.30]], s > 0 ? 0.78 : -0.795, s > 0 ? 0.795 : -0.78), canvasD);
  TB.add(extrudeX([[1.31, yT - 0.03], [1.335, yT - 0.03], [1.53, D.BELT + 0.02], [1.505, D.BELT + 0.02]], -0.78, 0.78), canvasD);   // rear curtain
  TB.build(top, 'topCanvas');
  const rearWin = new THREE.Mesh(new THREE.PlaneGeometry(0.7, 0.22), glassMat(0x8899a0, 0.35)); rearWin.position.set(0, 1.5, 1.39); rearWin.rotation.x = -0.25; top.add(rearWin);

  // ------------------------------------------------------------------ M60 pedestal mount (M151A2 "pedestal, M4")
  const mount = new THREE.Group(); mount.name = 'm60mount'; g.add(mount);
  const MB = builder({ dust: 0.3, mud: 0, yDust: 99 });
  MB.add(cylY(0.05, 0.85, 0, 0.88, 0.62, 10), steelD);                   // post from the floor
  MB.add(box(0.36, 0.03, 0.36, 0, 0.46, 0.62), steelD);                   // base plate
  MB.add(cylY(0.07, 0.08, 0, 1.33, 0.62, 10), steelD);                    // pintle socket
  MB.build(mount, 'pedestal', false);
  const gun = new THREE.Group(); gun.name = 'm60'; gun.position.set(0, 1.40, 0.62); mount.add(gun);
  const GB = builder(false), gunM = mat(0x1e201e), gunP = mat(0x2a2b28);
  GB.add(box(0.07, 0.10, 0.55, 0, 0.03, -0.12), gunM);                    // receiver
  GB.add(cylZ(0.016, 0.62, 0, 0.04, -0.68, 8), gunM);                     // barrel
  GB.add(cylZ(0.024, 0.08, 0, 0.04, -0.98, 8), gunM);                     // flash hider
  GB.add(box(0.03, 0.09, 0.03, 0, 0.0, -0.66), gunM);                     // gas cylinder / bipod folded
  GB.add(box(0.05, 0.08, 0.26, 0, 0.0, 0.27), gunP);                      // butt stock
  GB.add(box(0.10, 0.10, 0.14, 0.09, -0.01, -0.12), mat(PAL.od));         // 100-round ammo box hung on the right
  GB.add(box(0.03, 0.03, 0.16, 0, 0.12, -0.25), gunM);                    // carrying handle
  GB.add(box(0.03, 0.07, 0.03, 0, -0.05, 0.05), gunM);                    // pistol grip
  GB.build(gun, 'm60gun');

  // ------------------------------------------------------------------ wheels: knuckles that steer, hubs that travel, tyres that spin
  const wheels = M151.wheels.map((w, i) => {
    const side = Math.sign(w.x);
    const corner = new THREE.Group(); corner.name = 'corner' + w.id; corner.position.set(w.x, R, w.z); g.add(corner);
    const steerG = new THREE.Group(); corner.add(steerG);
    const wm = wheelMesh({ r: R, w: 0.18, rim: 'mil', tread: 'ndt', studs: 5 }, side, tyreM, rimM); steerG.add(wm);
    // brake drum backing plate (doesn't spin) and the hub
    const back = new THREE.Mesh(cylX(0.14, 0.03, -side * 0.05, 0, 0, 12), steelD); steerG.add(back);
    // a suspension arm from the body to the hub: drawn as a rod that we re-aim each frame
    const arm = new THREE.Mesh(new THREE.BoxGeometry(0.06, 0.05, 1), odD); arm.name = 'arm'; g.add(arm);
    const spring = new THREE.Mesh(new THREE.CylinderGeometry(0.07, 0.07, 1, 8, 1, true), mat(0x2a2c22, { side: THREE.DoubleSide })); g.add(spring);
    return { corner, steerG, wm, arm, spring, side, w, front: w.front };
  });

  const shell = [top.getObjectByName('topCanvas'), rearWin].filter(Boolean);
  const _a = V(), _b = V();
  const api = {
    group: g, shell, wheels, parts: { screen, top, mount, gun, star, spare },
    // dev/wheeled-ref.html ?mask=1: what the blueprint trace leaves out (seats, running gear, spare, can, fittings on top)
    maskSkip: /^(m151Seats|m151Under|m151Wells|m151Hitch|m151Tools|spare|spareCan|windscreen|screenFrame|top|topCanvas|m60mount|pedestal|m60|m60gun|antenna|decal)/,
    setVariant(v) {
      Object.assign(opts, v);
      screen.rotation.x = opts.screen === 'down' ? -1.62 : -0.12;   // folded flat onto the hood / raked back slightly
      top.visible = opts.top === 'canvas' && opts.screen !== 'down';
      mount.visible = opts.mount === 'm60';
    },
    // look: modelkit.lookFrom(sim); dt for the cosmetic bits
    animate(look, dt = 0) {
      for (let i = 0; i < wheels.length; i++) {
        const W = wheels[i], L = look?.wheels?.[i]; if (!L) continue;
        W.corner.position.y = R + L.dy - (L.flat || 0) * 0.08;
        W.steerG.rotation.y = -L.steer;
        W.wm.rotation.x = -L.spin;
        W.wm.rotation.z = W.side * (L.camber || 0) * 0.8;
        // arm: from the body pivot to the hub (independent: front A-arm inboard pivot / rear semi-trailing arm pivot)
        if (W.front) { _a.set(W.side * 0.30, 0.42, W.w.z); _b.set(W.w.x - W.side * 0.1, W.corner.position.y - 0.06, W.w.z); }
        else { _a.set(W.side * 0.25, 0.45, W.w.z - 0.45); _b.set(W.w.x - W.side * 0.1, W.corner.position.y - 0.02, W.w.z); }
        W.arm.position.copy(_a).add(_b).multiplyScalar(0.5); W.arm.lookAt(_b); W.arm.scale.set(1, 1, _a.distanceTo(_b));
        // coil spring between the arm and the body
        const top = 0.78, bot = W.corner.position.y + 0.02, sx = W.w.x - W.side * 0.28;
        W.spring.position.set(sx, (top + bot) / 2, W.w.z + (W.front ? 0.0 : -0.12)); W.spring.scale.set(1, top - bot, 1);
      }
    },
  };
  api.setVariant({});
  api.animate({ wheels: M151.wheels.map(() => ({ dy: 0, steer: 0, spin: 0 })) });
  return api;
}
