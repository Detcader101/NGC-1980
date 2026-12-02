// ngc/look-buildings: the lived-in world's architecture at near range (pure, worker-safe recipes on kit.js's Geo).
// What a 1980 Atlantic / European coastal house is made of between its corners, as geometry: walls with real openings,
// window reveals, frames, glazing bars, sills and heads; panelled doors in their reveals with architraves, fanlights and
// steps; roofs with fascias, bargeboards, ridge tiles, gutters and downpipes; chimney stacks with oversailing courses,
// flaunching and pots; quoins, string courses and door hoods.
//
// Two layers (LOD): what shapes the building (the wall with its holes, the reveals, the glass, sills, fascia, ridge,
// chimneys) goes into the chunk's NEAR mesh (drawn to ~520 m); the fine trim (frames, glazing bars, door panels,
// architraves, gutters, downpipes, quoins) into its DETAIL mesh (~240 m, world/visibility.js), through trim(g, fn):
// chunkgen.js sets g.trim to the detail Geo, and trim() draws with g's transform into it. Destroyed buildings collapse
// both ranges (chunkgen dyn.bld .dd, life.js).
//
// The openings are exactly where rooms.js cuts its inner walls (the same window rows, the same door gaps), so a room
// built behind the facade near the camera (interiors.js) lines up: the glass sits 0.13 m back in a 0.18 m wall, the
// door leaf on the wall's centre plane where the interior's leaf swings. The hole is 8 mm inside the inner wall's gap,
// so the shell's reveal is in front of the room's jamb (no z-fighting) and the room's jamb shows behind the frame.
//
// Gate: ARCH.on (RK 'surface' on the page; chunkgen sets it from opts.arch, the worker gets it in its request). Off, the
// classic recipes in models.js draw exactly as before (?rk=0).
import { col, shade, mixc, surf, SURF } from './kit.js';

export const ARCH = { on: false };
export function setArch(on) { ARCH.on = !!on; }

// a 0..1 hash of a seed and a salt (the same as rooms.js hash01; repeated here to keep the import graph light)
export const h01 = (seed, salt = 0) => { let h = (seed | 0) ^ Math.imul(salt + 0x9e3779b9 | 0, 0x85ebca6b); h = Math.imul(h ^ (h >>> 16), 0x7feb352d); h = Math.imul(h ^ (h >>> 15), 0x846ca68b); return ((h ^ (h >>> 16)) >>> 0) / 4294967296; };
const pickH = (arr, seed, salt) => arr[Math.floor(h01(seed, salt) * arr.length) % arr.length];

// ------------------------------------------------------------------------------------------- palette
const G = SURF.GLASS;
export const AC = {
  GLASS: surf(col(0x1f2a33), G), GLASS_B: surf(col(0x27323a), G),
  CURT: [0x6e6458, 0x7a4e3c, 0x8e8670, 0x56604e, 0x5c4a6a].map(h => surf(col(h), G)), NET: surf(col(0x9a9890), G), BLIND: surf(col(0x8e8670), G),
  WHITE: col(0xeceae2), CREAM: col(0xe2dcc6), BROWN: col(0x4a3424), BLACK: col(0x222224), GREEN: col(0x2f4a36), ALU: col(0x9a9c98),
  GUTTER: col(0x26282a), GUTTER_G: col(0x6e7072), SILL: col(0xa8a49a), SILL_W: col(0xdedad0), STONE: col(0x9a9384),
  FLAUNCH: col(0x8e8b84), POT: col(0x9a5a3e), POT2: col(0x7a6a5a), LEAD: col(0x4a4e52), BRASS: col(0xb89a4a), STEP: col(0x9a958a),
  RIDGE_T: col(0x8e4a33), RIDGE_S: col(0x3d424a), FASCIA_W: col(0xe6e4dc), FASCIA_B: col(0x3a2c22),
};
export const FRAMES = [AC.WHITE, AC.WHITE, AC.WHITE, AC.CREAM, AC.BROWN, AC.BLACK, AC.GREEN, AC.ALU];

// ------------------------------------------------------------------------------------------- helpers
// draw into g.trim (the detail layer) with g's transform; without a trim layer, into g itself
export function trim(g, fn) {
  const T = g.trim; if (!T || T === g) return fn(g);
  const s = [g.p, g.c, g.sc, g.ao, g.tris, g.aok];
  g.p = T.p; g.c = T.c; g.sc = T.sc; g.ao = T.ao; g.tris = T.tris; g.aok = 0;
  try { return fn(g); } finally { T.tris = g.tris; [g.p, g.c, g.sc, g.ao, g.tris, g.aok] = s; }
}
// a quad in the local frame wound to face the local direction n
export function faceL(g, a, b, c, d, color, n) {
  const m = g.m;
  g.faceW(g.at(...a), g.at(...b), g.at(...c), g.at(...d), color, m[0] * n[0] + m[1] * n[1] + m[2] * n[2], m[3] * n[0] + m[4] * n[1] + m[5] * n[2], m[6] * n[0] + m[7] * n[1] + m[8] * n[2]);
}
// a box from (x0, y0, z0) to (x1, y1, z1) with face mask skip (Geo.box's: 1 bottom 2 top 4 -z 8 +z 16 -x 32 +x), no AO
export function boxA(g, x0, y0, z0, x1, y1, z1, c, skip = 0, top) {
  const k = g.aok; g.aok = 0; g.box((x0 + x1) / 2, y0, (z0 + z1) / 2, x1 - x0, y1 - y0, z1 - z0, c, skip, top); g.aok = k; return g;
}

// A wall on the plane z = zf (facing +z) from x0..x1, y0..y1 with rectangular holes [{ x0, x1, y0, y1 }]: a grid over
// every hole edge (shared vertices everywhere: no T-junction cracks), the cells inside a hole left out. The bottom row
// gets the wall's contact occlusion as Geo.box would.
export function wallZ(g, x0, x1, y0, y1, zf, holes, c) {
  const xs = [x0, x1], ys = [y0, y1];
  for (const h of holes) { for (const x of [h.x0, h.x1]) if (x > x0 + 1e-3 && x < x1 - 1e-3) xs.push(x); for (const y of [h.y0, h.y1]) if (y > y0 + 1e-3 && y < y1 - 1e-3) ys.push(y); }
  const sx = [...new Set(xs.map(v => Math.round(v * 1e4) / 1e4))].sort((a, b) => a - b), sy = [...new Set(ys.map(v => Math.round(v * 1e4) / 1e4))].sort((a, b) => a - b);
  for (let j = 0; j + 1 < sy.length; j++) for (let i = 0; i + 1 < sx.length; i++) {
    const xa = sx[i], xb = sx[i + 1], ya = sy[j], yb = sy[j + 1], xm = (xa + xb) / 2, ym = (ya + yb) / 2;
    if (holes.some(h => xm > h.x0 && xm < h.x1 && ym > h.y0 && ym < h.y1)) continue;
    g.quad([xa, ya, zf], [xb, ya, zf], [xb, yb, zf], [xa, yb, zf], c);
    if (j === 0) g._ao(y1 - y0);
  }
}
// the four faces inside a hole, from the wall face zf back to zb (jambs, head; the bottom unless a sill covers it)
export function reveal(g, h, zf, zb, c, bottom = false) {
  const { x0, x1, y0, y1 } = h, cj = shade(c, 0.9);
  faceL(g, [x0, y0, zb], [x0, y0, zf], [x0, y1, zf], [x0, y1, zb], cj, [1, 0, 0]);
  faceL(g, [x1, y0, zf], [x1, y0, zb], [x1, y1, zb], [x1, y1, zf], cj, [-1, 0, 0]);
  faceL(g, [x0, y1, zb], [x0, y1, zf], [x1, y1, zf], [x1, y1, zb], shade(c, 0.72), [0, -1, 0]);
  if (bottom) faceL(g, [x0, y0, zf], [x0, y0, zb], [x1, y0, zb], [x1, y0, zf], c, [0, 1, 0]);
}
// a flat bar in front of a plane: its face at z (facing +z) and its two long sides back to zb; vertical or horizontal
function bar(g, x0, y0, x1, y1, z, zb, c) {
  g.quad([x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z], c);
  if (x1 - x0 < y1 - y0) { faceL(g, [x0, y0, zb], [x0, y0, z], [x0, y1, z], [x0, y1, zb], shade(c, 0.85), [-1, 0, 0]); faceL(g, [x1, y0, z], [x1, y0, zb], [x1, y1, zb], [x1, y1, z], shade(c, 0.85), [1, 0, 0]); }
  else { faceL(g, [x0, y1, z], [x1, y1, z], [x1, y1, zb], [x0, y1, zb], shade(c, 1.05), [0, 1, 0]); faceL(g, [x0, y0, zb], [x1, y0, zb], [x1, y0, z], [x0, y0, z], shade(c, 0.7), [0, -1, 0]); }
}

// ------------------------------------------------------------------------------------------- windows
// The depths (m back from the wall face zf): the frame's face at 0.10, the glass at 0.13, the reveal to 0.16.
export const WD = { FR: 0.10, GL: 0.13, RV: 0.16 };
// A window in the hole h ({ x0, x1, y0, y1 }: the glass rect as rooms.js knows it) on the wall z = zf.
// o: { wall (reveal colour), frame, style: 'sash' | 'case' | 'cot' | 'pict' | 'lancet', bars: [nx, ny], sill: colour
// | null, head: colour | null (a lintel / soldier course over it), seed (curtains), surround: colour | null }
export function windowA(g, h, zf, o) {
  const e = 0.008, H = { x0: h.x0 + e, x1: h.x1 - e, y0: h.y0 + e, y1: h.y1 - e };
  const zfr = zf - WD.FR, zg = zf - WD.GL, zb = zf - WD.RV, w = H.x1 - H.x0, hh = H.y1 - H.y0, cx = (H.x0 + H.x1) / 2;
  reveal(g, H, zf, zb, o.wall, !o.sill);
  // the glass, and what is behind it: curtains drawn to the sides, nets across the lower part, a blind half down
  const k = h01(o.seed | 0, 7), cur = AC.CURT[Math.floor(h01(o.seed | 0, 8) * AC.CURT.length)];
  const gq = (x0, y0, x1, y1, c) => g.quad([x0, y0, zg], [x1, y0, zg], [x1, y1, zg], [x0, y1, zg], c);
  if (k < 0.3) gq(H.x0, H.y0, H.x1, H.y1, AC.GLASS);
  else if (k < 0.65) { const cw = Math.min(0.3, w * 0.2); gq(H.x0, H.y0, H.x0 + cw, H.y1, cur); gq(H.x0 + cw, H.y0, H.x1 - cw, H.y1, AC.GLASS); gq(H.x1 - cw, H.y0, H.x1, H.y1, cur); }
  else if (k < 0.85) { const yn = H.y0 + hh * 0.55; gq(H.x0, H.y0, H.x1, yn, AC.NET); gq(H.x0, yn, H.x1, H.y1, AC.GLASS_B); }
  else { const yb = H.y1 - hh * 0.35; gq(H.x0, H.y0, H.x1, yb, AC.GLASS); gq(H.x0, yb, H.x1, H.y1, AC.BLIND); }
  // the sill: stone / concrete / painted, projecting with a drip, its top on the hole's bottom
  if (o.sill) boxA(g, H.x0 - 0.07, H.y0 - 0.065, zg, H.x1 + 0.07, H.y0, zf + 0.06, o.sill, 4);
  if (o.head) boxA(g, H.x0 - 0.12, H.y1, zf - 0.01, H.x1 + 0.12, H.y1 + (o.headH || 0.18), zf + 0.02, o.head, 5);
  // the trim: frame, sashes / casements, glazing bars, the surround
  trim(g, g => {
    const f = o.frame, fw = o.style === 'pict' ? 0.05 : 0.06, fb = 0.075;
    bar(g, H.x0, H.y0, H.x0 + fw, H.y1, zfr, zg, f); bar(g, H.x1 - fw, H.y0, H.x1, H.y1, zfr, zg, f);
    bar(g, H.x0 + fw, H.y1 - fw, H.x1 - fw, H.y1, zfr, zg, f); bar(g, H.x0 + fw, H.y0, H.x1 - fw, H.y0 + fb, zfr, zg, f);
    const zbar = zg + 0.022, gx0 = H.x0 + fw, gx1 = H.x1 - fw, gy0 = H.y0 + fb, gy1 = H.y1 - fw;
    const [nx, ny] = o.bars || [1, 1];
    if (o.style === 'sash') {   // two sashes: the meeting rail, the upper sash's stiles proud of the lower's
      const ym = (gy0 + gy1) / 2 + 0.03;
      bar(g, gx0, ym - 0.03, gx1, ym + 0.03, zfr - 0.005, zg, f);
      bar(g, gx0, ym + 0.03, gx0 + 0.035, gy1, zfr - 0.01, zg, f); bar(g, gx1 - 0.035, ym + 0.03, gx1, gy1, zfr - 0.01, zg, f);
      for (let i = 1; i < nx; i++) { const x = gx0 + (gx1 - gx0) * i / nx; bar(g, x - 0.014, gy0, x + 0.014, ym - 0.03, zbar, zg, f); bar(g, x - 0.014, ym + 0.03, x + 0.014, gy1, zbar, zg, f); }
      for (const [a, b] of [[gy0, ym - 0.03], [ym + 0.03, gy1]]) for (let j = 1; j < ny; j++) { const y = a + (b - a) * j / ny; bar(g, gx0, y - 0.013, gx1, y + 0.013, zbar, zg, f); }
    } else if (o.style === 'pict') {   // a 1970s replacement: one big pane, a top-hung vent over a transom
      const yt = gy1 - Math.min(0.38, (gy1 - gy0) * 0.28);
      bar(g, gx0, yt - 0.03, gx1, yt + 0.03, zfr, zg, f);
      if (w > 1.1) { const x = cx; bar(g, x - 0.03, yt + 0.03, x + 0.03, gy1, zfr, zg, f); }
    } else {   // casements: a mullion in two-light windows, a transom, small panes (cottages)
      const nm = o.style === 'cot' ? Math.max(2, nx) : w > 0.9 ? 2 : 1;
      for (let i = 1; i < nm; i++) { const x = gx0 + (gx1 - gx0) * i / nm; bar(g, x - 0.035, gy0, x + 0.035, gy1, zfr, zg, f); }
      if (o.style !== 'cot' && hh > 1.0) { const yt = gy1 - 0.34; bar(g, gx0, yt - 0.03, gx1, yt + 0.03, zfr, zg, f); }
      if (o.style === 'cot') for (let j = 1; j < ny; j++) { const y = gy0 + (gy1 - gy0) * j / ny; bar(g, gx0, y - 0.013, gx1, y + 0.013, zbar, zg, f); }
    }
    if (o.surround) {   // a painted / stone surround on the wall face (architrave), proud by 3 cm
      const s = o.surround, sw = 0.13, zs = zf + 0.03;
      bar(g, H.x0 - sw, H.y0 - (o.sill ? 0 : sw), H.x0, H.y1 + sw, zs, zf, s); bar(g, H.x1, H.y0 - (o.sill ? 0 : sw), H.x1 + sw, H.y1 + sw, zs, zf, s);
      bar(g, H.x0, H.y1, H.x1, H.y1 + sw, zs, zf, s);
      if (!o.sill) bar(g, H.x0, H.y0 - sw, H.x1, H.y0, zs, zf, s);
    }
  });
  return H;
}

// ------------------------------------------------------------------------------------------- doors
// A door in the gap x0..x1 (the gap rooms.js leaves) from the plinth top (0.25) to h1, on the wall z = zf. The leaf on
// the wall's centre plane (zf - 0.09, where interiors.js swings the room's leaf). o: { wall, leaf (colour), frame,
// kind: 'panel' | 'ledged' | 'glazed' | 'shop', fan (fanlight height), arch (surround colour), step: true }
export function doorA(g, x0, x1, h1, zf, o) {
  const e = 0.008, X0 = x0 + e, X1 = x1 - e, Y0 = 0.25, Y1 = h1 - e, zl = zf - 0.09, zb = zf - 0.12, w = X1 - X0, cx = (X0 + X1) / 2;
  reveal(g, { x0: X0, x1: X1, y0: Y0, y1: Y1 }, zf, zb, o.wall, false);
  const fan = o.fan || 0, yl = Y1 - fan, leaf = o.leaf, kind = o.kind || 'panel';
  g.quad([X0, Y0, zl], [X1, Y0, zl], [X1, yl, zl], [X0, yl, zl], leaf);
  if (fan > 0) g.quad([X0, yl, zl - 0.01], [X1, yl, zl - 0.01], [X1, Y1, zl - 0.01], [X0, Y1, zl - 0.01], AC.GLASS);
  if (o.step !== false) {   // the stone step (the same box the classic recipe drew: rooms.js frontSteps walks on it)
    boxA(g, cx - (w + 0.6) / 2, -0.18, zf + 0.05, cx + (w + 0.6) / 2, 0, zf + 0.85, AC.STEP, 1);
  }
  trim(g, g => {
    const f = o.frame || AC.WHITE, fw = 0.055, zf2 = zl + 0.035;
    bar(g, X0, Y0, X0 + fw, Y1, zf2, zl, f); bar(g, X1 - fw, Y0, X1, Y1, zf2, zl, f); bar(g, X0 + fw, Y1 - fw, X1 - fw, Y1, zf2, zl, f);
    if (fan > 0) bar(g, X0 + fw, yl - 0.035, X1 - fw, yl + 0.035, zf2, zl, f);
    const lx0 = X0 + fw, lx1 = X1 - fw, ly1 = fan > 0 ? yl - 0.035 : Y1 - fw, zp = zl + 0.016, pc = shade(leaf, 1.12);
    if (kind === 'panel') {   // four / six fielded panels
      const rows = ly1 - Y0 > 1.7 ? 3 : 2, mx = 0.12, my = 0.12, pw = (lx1 - lx0 - mx * 3) / 2;
      const ph = [0.5, 0.75, 1];
      let y = Y0 + my + 0.06;
      for (let j = 0; j < rows; j++) {
        const hh = rows === 3 ? [0.55, 0.5, 0.6][j] * (ly1 - Y0 - my * 4 - 0.06) / 1.65 : (ly1 - Y0 - my * 3 - 0.06) / 2;
        for (let i = 0; i < 2; i++) { const px = lx0 + mx + i * (pw + mx); bar(g, px, y, px + pw, y + hh, zp, zl, pc); }
        y += hh + my;
      }
      void ph;
    } else if (kind === 'glazed') {   // a half-glazed door: the glass above the lock rail, a bar across it
      const yr = Y0 + (ly1 - Y0) * 0.48;
      g.quad([lx0 + 0.1, yr + 0.08, zl + 0.004], [lx1 - 0.1, yr + 0.08, zl + 0.004], [lx1 - 0.1, ly1 - 0.1, zl + 0.004], [lx0 + 0.1, ly1 - 0.1, zl + 0.004], AC.GLASS_B);
      bar(g, lx0 + 0.1, Y0 + 0.15, lx1 - 0.1, yr - 0.05, zp, zl, pc);
    } else if (kind === 'ledged') {   // a cottage's ledged and braced boards: the ledges and the brace show
      for (const y of [Y0 + 0.25, (Y0 + ly1) / 2, ly1 - 0.25]) bar(g, lx0, y - 0.07, lx1, y + 0.07, zp, zl, shade(leaf, 0.9));
    }
    // the furniture: a letter plate and a knob (brass or black)
    const hw = kind === 'ledged' ? AC.BLACK : AC.BRASS, hx = cx + (o.hingeR ? -1 : 1) * (w / 2 - 0.16);
    bar(g, hx - 0.025, Y0 + 0.92, hx + 0.025, Y0 + 0.98, zl + 0.05, zl, hw);
    if (kind !== 'ledged') bar(g, cx - 0.14, Y0 + 0.78, cx + 0.14, Y0 + 0.83, zl + 0.022, zl, hw);
    if (o.arch) {   // the architrave on the wall face round the door
      const s = o.arch, sw = 0.11, zs = zf + 0.03;
      bar(g, X0 - sw, Y0, X0, Y1 + sw, zs, zf, s); bar(g, X1, Y0, X1 + sw, Y1 + sw, zs, zf, s); bar(g, X0, Y1, X1, Y1 + sw, zs, zf, s);
    }
  });
}
// a hood over a door on two brackets (flat, leaded) or a small gabled canopy, on the wall z = zf over x, at y
export function doorHood(g, x, y, zf, w, kind, c, roofC) {
  if (kind === 'gable') {
    const hw = w / 2 + 0.25, dep = 0.75, rise = 0.45;
    boxA(g, x - hw, y, zf, x + hw, y + 0.08, zf + dep, c, 0);
    faceL(g, [x - hw - 0.04, y + 0.08, zf + dep + 0.04], [x, y + 0.08 + rise, zf + dep + 0.04], [x, y + 0.08 + rise, zf], [x - hw - 0.04, y + 0.08, zf], roofC, [-rise, hw, 0]);
    faceL(g, [x + hw + 0.04, y + 0.08, zf + dep + 0.04], [x + hw + 0.04, y + 0.08, zf], [x, y + 0.08 + rise, zf], [x, y + 0.08 + rise, zf + dep + 0.04], roofC, [rise, hw, 0]);
    g.tri([x - hw, y + 0.08, zf + dep], [x + hw, y + 0.08, zf + dep], [x, y + 0.08 + rise - 0.03, zf + dep], c);
  } else {
    boxA(g, x - w / 2 - 0.2, y, zf, x + w / 2 + 0.2, y + 0.12, zf + 0.6, c, 4);
    boxA(g, x - w / 2 - 0.22, y + 0.12, zf, x + w / 2 + 0.22, y + 0.16, zf + 0.64, roofC || AC.LEAD, 4);
  }
  trim(g, g => { for (const s of [-1, 1]) { const bx = x + s * (w / 2 + 0.05); faceL(g, [bx - 0.04, y, zf], [bx - 0.04, y, zf + 0.5], [bx - 0.04, y - 0.4, zf], [bx - 0.04, y - 0.4, zf], c, [-1, 0, 0]); faceL(g, [bx + 0.04, y, zf + 0.5], [bx + 0.04, y, zf], [bx + 0.04, y - 0.4, zf], [bx + 0.04, y - 0.4, zf], c, [1, 0, 0]); boxA(g, bx - 0.04, y - 0.05, zf, bx + 0.04, y, zf + 0.5, c, 4); } });
}

// ------------------------------------------------------------------------------------------- roofs
// A gable roof as kit.js's gable (the same planes, so ruins and damage overlays still fit), plus: fascia boards along
// the eaves and bargeboards up the verges (the roof has thickness), a ridge of half-round ridge tiles, and in the trim
// layer gutters along both eaves, downpipes at their ends to the ground (y = 0 of the frame) with shoes, and the gable
// verge's undercloak. ridge along x; w x d box top at y0; h rise; o overhang. opt: { fascia, gutter, ridge, pipes, verge }
export function roofGable(g, x, y0, z, w, d, h, roofC, gableC, o = 0.35, opt = {}) {
  // the planes (kit.js gable's, with the verge overhang per side: opt.ov [-x, +x], terraces share their party walls)
  const [ovl, ovr] = opt.ov || [o, o];
  const x0 = x - w / 2 - ovl, x1 = x + w / 2 + ovr, z0 = z - d / 2 - o, z1 = z + d / 2 + o, yr = y0 + h, ye = y0 - o * h / (d / 2), ys = ye - 0.12;
  g.quad([x0, ye, z1], [x1, ye, z1], [x1, yr, z], [x0, yr, z], roofC);
  g.quad([x1, ye, z0], [x0, ye, z0], [x0, yr, z], [x1, yr, z], roofC);
  { const sc = shade(roofC, 0.55), gx0 = x - w / 2, gx1 = x + w / 2, sof = (xa, xb, za, zb) => { if (xb - xa > 1e-3 && zb - za > 1e-3) g.quad([xa, ys, zb], [xa, ys, za], [xb, ys, za], [xb, ys, zb], sc); };
    sof(x0, x1, z1 - o, z1); sof(x0, x1, z0, z0 + o); sof(x0, gx0, z0 + o, z1 - o); sof(gx1, x1, z0 + o, z1 - o); }
  if (gableC) { const gx0 = x - w / 2, gx1 = x + w / 2; g.tri([gx1, y0, z + d / 2], [gx1, y0, z - d / 2], [gx1, yr - 0.02, z], gableC); g.tri([gx0, y0, z - d / 2], [gx0, y0, z + d / 2], [gx0, yr - 0.02, z], gableC); }
  const fc = opt.fascia || AC.FASCIA_W, rc = opt.ridge || shade(roofC, 0.8), t = 0.06;
  // fascia: the eave's edge, from the soffit up to the roof plane
  for (const s of [1, -1]) { const zz = s > 0 ? z1 : z0; faceL(g, [x0, ys, zz], [x1, ys, zz], [x1, ye + t, zz], [x0, ye + t, zz], fc, [0, 0, s]); }
  // bargeboards: the verges' edge, a strip under each slope at both gable ends
  const slope = (zz) => ye + (yr - ye) * (1 - Math.abs(zz - z) / (d / 2 + o));
  if (opt.verge !== false) for (const sx of [1, -1]) {
    const xx = sx > 0 ? x1 : x0, vb = opt.barge || fc;
    for (const sz of [1, -1]) {
      const za = z, zb = sz > 0 ? z1 : z0;
      faceL(g, [xx, slope(za) + t, za], [xx, slope(zb) + t, zb], [xx, slope(zb) - 0.2, zb], [xx, slope(za) - 0.2, za], vb, [sx, 0, 0]);
      faceL(g, [xx, slope(za) - 0.2, za], [xx, slope(zb) - 0.2, zb], [xx - sx * 0.05, slope(zb) - 0.2, zb], [xx - sx * 0.05, slope(za) - 0.2, za], shade(vb, 0.7), [0, -1, 0]);
    }
  }
  // the ridge: half-round tiles (a low three-sided cap) along the ridge, end to end
  const rw = 0.15, rh = 0.11;
  faceL(g, [x0, yr - 0.03, z + rw], [x1, yr - 0.03, z + rw], [x1, yr + rh, z + rw * 0.45], [x0, yr + rh, z + rw * 0.45], rc, [0, 0.6, 1]);
  faceL(g, [x0, yr + rh, z - rw * 0.45], [x1, yr + rh, z - rw * 0.45], [x1, yr - 0.03, z - rw], [x0, yr - 0.03, z - rw], rc, [0, 0.6, -1]);
  g.quad([x0, yr + rh, z + rw * 0.45], [x1, yr + rh, z + rw * 0.45], [x1, yr + rh, z - rw * 0.45], [x0, yr + rh, z - rw * 0.45], shade(rc, 1.08));
  for (const sx of [1, -1]) { const xx = sx > 0 ? x1 : x0; faceL(g, [xx, yr - 0.03, z + rw], [xx, yr + rh, z + rw * 0.45], [xx, yr + rh, z - rw * 0.45], [xx, yr - 0.03, z - rw], rc, [sx, 0, 0]); }
  if (opt.gutter !== false) trim(g, g => {
    const gc = opt.gutter || AC.GUTTER;
    for (const s of [1, -1]) {
      const zz = s > 0 ? z1 : z0, zo = zz + s * 0.12;
      boxA(g, x0, ys - 0.02, Math.min(zz, zo), x1, ys + 0.09, Math.max(zz, zo), gc, s > 0 ? 4 : 8);
      if (opt.pipes !== false) for (const sx of opt.pipeX || [1, -1]) {   // a downpipe at the end: offset back to the wall, down to the ground
        const px = sx * (w / 2 - 0.18) + x, zw = s > 0 ? z + d / 2 : z - d / 2, zp = zw + s * 0.07;
        g.strut([px, ys - 0.02, zz + s * 0.06], [px, ys - 0.35, zp], 0.075, gc);
        boxA(g, px - 0.035, 0.12, Math.min(zp - 0.035, zp + 0.035), px + 0.035, ys - 0.35, Math.max(zp - 0.035, zp + 0.035), gc, 3);
        boxA(g, px - 0.04, 0.0, Math.min(zp - 0.04, zp + s * 0.16), px + 0.04, 0.12, Math.max(zp - 0.04, zp + s * 0.16), gc, 1);   // the shoe
        for (let yb = 1.4; yb < ys - 0.5; yb += 1.8) boxA(g, px - 0.05, yb, Math.min(zw, zp + s * 0.045), px + 0.05, yb + 0.05, Math.max(zw, zp + s * 0.045), gc, 0);   // brackets
      }
    }
  });
}
// a hipped roof as kit.js's hip, with fascia and gutters all round, hip and ridge tiles
export function roofHip(g, x, y0, z, w, d, h, roofC, o = 0.35, opt = {}) {
  g.hip(x, y0, z, w, d, h, roofC, o);
  const x0 = x - w / 2 - o, x1 = x + w / 2 + o, z0 = z - d / 2 - o, z1 = z + d / 2 + o, yr = y0 + h, ye = y0 - o * 0.5, rh = Math.max(0, (w - d) / 2);
  const fc = opt.fascia || AC.FASCIA_W, rc = opt.ridge || shade(roofC, 0.8), ys = ye - 0.14;
  // the soffit all round (kit.js hip has none) and the fascia
  const sc = shade(roofC, 0.55), gx0 = x - w / 2, gx1 = x + w / 2, gz0 = z - d / 2, gz1 = z + d / 2;
  for (const [a, b, c, e] of [[x0, gz1, x1, z1], [x0, z0, x1, gz0], [x0, gz0, gx0, gz1], [gx1, gz0, x1, gz1]]) g.quad([a, ys, e], [a, ys, b], [c, ys, b], [c, ys, e], sc);
  faceL(g, [x0, ys, z1], [x1, ys, z1], [x1, ye + 0.05, z1], [x0, ye + 0.05, z1], fc, [0, 0, 1]);
  faceL(g, [x0, ys, z0], [x1, ys, z0], [x1, ye + 0.05, z0], [x0, ye + 0.05, z0], fc, [0, 0, -1]);
  faceL(g, [x0, ys, z0], [x0, ys, z1], [x0, ye + 0.05, z1], [x0, ye + 0.05, z0], fc, [-1, 0, 0]);
  faceL(g, [x1, ys, z0], [x1, ys, z1], [x1, ye + 0.05, z1], [x1, ye + 0.05, z0], fc, [1, 0, 0]);
  // ridge and hip tiles: a thin strut along each
  const ra = [x - rh, yr + 0.04, z], rb = [x + rh, yr + 0.04, z];
  if (rh > 0.05) g.strut(ra, rb, 0.2, rc);
  for (const [c, r] of [[[x0, ye + 0.04, z0], ra], [[x0, ye + 0.04, z1], ra], [[x1, ye + 0.04, z0], rb], [[x1, ye + 0.04, z1], rb]]) g.strut(c, r, 0.16, rc);
  if (opt.gutter !== false) trim(g, g => {
    const gc = opt.gutter || AC.GUTTER;
    boxA(g, x0, ys - 0.02, z1, x1, ys + 0.09, z1 + 0.12, gc, 4); boxA(g, x0, ys - 0.02, z0 - 0.12, x1, ys + 0.09, z0, gc, 8);
    boxA(g, x0 - 0.12, ys - 0.02, z0, x0, ys + 0.09, z1, gc, 32); boxA(g, x1, ys - 0.02, z0, x1 + 0.12, ys + 0.09, z1, gc, 16);
    for (const [px, pz, s] of [[x - w / 2 + 0.18, z + d / 2 + 0.07, 1], [x + w / 2 - 0.18, z - d / 2 - 0.07, -1]]) {
      g.strut([px, ys - 0.02, pz + s * (o - 0.01)], [px, ys - 0.35, pz], 0.075, gc);
      boxA(g, px - 0.035, 0.12, pz - 0.035, px + 0.035, ys - 0.35, pz + 0.035, gc, 3);
      boxA(g, px - 0.04, 0, Math.min(pz - 0.04, pz + s * 0.16), px + 0.04, 0.12, Math.max(pz - 0.04, pz + s * 0.16), gc, 1);
    }
  });
}

// ------------------------------------------------------------------------------------------- chimneys
// a stack from y0 (inside the roof) to top: two oversailing courses under a cement-flaunched cap, n clay pots; the
// stack is w x dd. Returns the smoke point.
export function stackA(g, x, y0, z, top, c, n = 2, w = 0.82, dd = 0.58, potC = AC.POT) {
  boxA(g, x - w / 2, y0, z - dd / 2, x + w / 2, top - 0.3, z + dd / 2, c, 1);
  boxA(g, x - w / 2 - 0.05, top - 0.3, z - dd / 2 - 0.05, x + w / 2 + 0.05, top - 0.22, z + dd / 2 + 0.05, shade(c, 0.92), 0);
  boxA(g, x - w / 2, top - 0.22, z - dd / 2, x + w / 2, top - 0.1, z + dd / 2, c, 1);
  boxA(g, x - w / 2 - 0.06, top - 0.1, z - dd / 2 - 0.06, x + w / 2 + 0.06, top - 0.03, z + dd / 2 + 0.06, shade(c, 0.9), 0);
  // flaunching: a shallow cement pyramid the pots bed into
  g.push(x, top - 0.03, z); g.pyramid(0, 0, 0, w + 0.02, dd + 0.02, 0.1, AC.FLAUNCH); g.pop();
  for (let i = 0; i < n; i++) {
    const px = x + (n === 1 ? 0 : (i / (n - 1) - 0.5) * (w - 0.3)), ph = 0.42 + 0.12 * ((i * 7 + 3) % 3) / 2;
    g.cyl(px, top, z, 0.12, ph, 8, potC, 0, 0.1);
    g.cyl(px, top + ph, z, 0.125, 0.06, 8, shade(potC, 0.85), 2, 0.125, AC.BLACK);
  }
  return [x, top + 0.6, z];
}

// ------------------------------------------------------------------------------------------- facades
// The window rows as models.js windowsZ / rooms.js winRow lay them out (the shared truth: rooms cut the same holes).
export function rowPos(x0, x1, floors, fh, opt = {}) {
  const n = Math.max(1, Math.floor((x1 - x0) / (opt.spacing || 2.7))), ww = opt.w || 1.0, wh = opt.h || 1.25, out = [];
  for (let f = 0; f < floors; f++) for (let i = 0; i < n; i++) {
    const cx = x0 + (i + 0.5) * (x1 - x0) / n; if (opt.skip !== undefined && opt.skip !== null && f === 0 && Math.abs(cx - opt.skip) < 1.3) continue;
    const y0 = f * fh + (opt.sill || 0.95); out.push({ x0: cx - ww / 2, x1: cx + ww / 2, y0, y1: y0 + wh, f, i, cx });
  }
  return out;
}
// A whole facade on the plane z = zf over x0..x1, from yb to yt: the wall with its openings, the windows in them, the
// door(s). wins from rowPos; doors [{ x0, x1, h1, ...doorA opts }]. st: the building's style (styleOf).
export function facade(g, x0, x1, yb, yt, zf, wins, doors, wallC, st, seed) {
  const holes = wins.map(h => ({ x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: h.y0 + 0.008, y1: h.y1 - 0.008 }));
  for (const d of doors) holes.push({ x0: d.x0 + 0.008, x1: d.x1 - 0.008, y0: 0.25, y1: d.h1 - 0.008 });
  wallZ(g, x0, x1, yb, yt, zf, holes, wallC);
  wins.forEach((h, k) => windowA(g, h, zf, { wall: st.reveal || wallC, frame: st.frame, style: st.win, bars: st.bars, sill: st.sill, head: st.head, headH: st.headH, surround: st.surround, seed: (seed | 0) + k * 131 + Math.round(zf * 10) }));
  for (const d of doors) doorA(g, d.x0, d.x1, d.h1, zf, { wall: st.reveal || wallC, frame: st.frame, arch: st.doorArch, ...d });
}
// A building's style, from its seed and wall: frames, window type, sills, heads, gutters, fascias, ridge, quoins.
// stone: a stone wall (cottage / chapel); brick: a brick wall; else render / paint.
export function styleOf(seed, wallC, kind = 'house') {
  const a = h01(seed, 31), b = h01(seed, 32), c = h01(seed, 33);
  const stone = wallC.s === SURF.STONE, brick = wallC.s === SURF.BRICK;
  const win = kind === 'cottage' ? (a < 0.6 ? 'cot' : 'case') : kind === 'terrace' ? (a < 0.65 ? 'sash' : a < 0.85 ? 'pict' : 'case') : a < 0.35 ? 'sash' : a < 0.7 ? 'case' : 'pict';
  const frame = win === 'pict' ? (b < 0.5 ? AC.BROWN : b < 0.75 ? AC.ALU : AC.WHITE) : kind === 'cottage' && b < 0.25 ? AC.BLACK : b < 0.1 ? AC.GREEN : b < 0.18 ? AC.CREAM : AC.WHITE;
  const bars = win === 'sash' ? (c < 0.5 ? [2, 2] : [1, 1]) : win === 'cot' ? [2, 3] : [1, 1];
  const sill = stone ? AC.STONE : brick ? (c < 0.5 ? AC.SILL : AC.STONE) : c < 0.5 ? AC.SILL : c < 0.8 ? AC.SILL_W : shade(wallC, 0.85);
  const head = stone && kind !== 'chapel' ? shade(AC.STONE, 1.05) : brick && c < 0.6 ? shade(wallC, 0.85) : null;
  const surround = !stone && !brick && kind === 'terrace' && b > 0.55 ? (b > 0.8 ? AC.CREAM : AC.WHITE) : null;
  const dark = h01(seed, 34) < 0.35;
  return {
    win, frame, bars, sill, head, headH: stone ? 0.2 : 0.075, surround,
    fascia: dark ? AC.FASCIA_B : AC.FASCIA_W, gutter: h01(seed, 35) < 0.7 ? AC.GUTTER : AC.GUTTER_G,
    quoins: (stone || (!brick && h01(seed, 36) < 0.3)) ? (stone ? shade(AC.STONE, 1.1) : AC.CREAM) : null,
    band: !stone && h01(seed, 37) < 0.35, doorArch: !stone && h01(seed, 38) < 0.5 ? (surround || AC.WHITE) : null,
    hood: h01(seed, 39) < 0.35 ? 'flat' : h01(seed, 39) < 0.55 ? 'gable' : null,
  };
}
// quoins: alternating long and short dressed blocks up a corner at x (local), the wall faces z = zf (+z) and x = xs
// facing +x (sx = side sign), from y0 to y1; in the trim layer
export function quoins(g, x, zf, sx, y0, y1, c) {
  trim(g, g => {
    let k = 0;
    for (let y = y0; y + 0.28 <= y1; y += 0.3, k++) {
      const lf = k % 2 ? 0.25 : 0.45, ls = k % 2 ? 0.45 : 0.25;
      const xa = sx > 0 ? x - lf : x, xb = sx > 0 ? x + 0.02 : x + lf;
      boxA(g, Math.min(xa, xb), y, zf - 0.001, Math.max(xa, xb), y + 0.28, zf + 0.02, c, 1 | 4 | (sx > 0 ? 32 : 16));
      boxA(g, sx > 0 ? x : x - 0.02, y, zf - ls, sx > 0 ? x + 0.02 : x, y + 0.28, zf, c, 1 | 8 | (sx > 0 ? 16 : 32));
    }
  });
}
