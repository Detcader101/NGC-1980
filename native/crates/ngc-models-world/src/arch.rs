//! `game/js/world/arch.js`: the lived-in world's architecture at near range (walls with real openings, windows in
//! reveals with frames, sashes and glazing bars, panelled doors, roofs with fascias, ridges, gutters and downpipes,
//! chimney stacks, quoins, string courses, door hoods), on kit.js's `Geo`.
//!
//! Two layers: what shapes the building goes into the Geo itself (the chunk's near mesh); the fine trim goes into
//! `g.trim` when it is set (chunkgen sets the detail Geo there), drawn with the near Geo's transform and weathering
//! ([`trim`]).
//!
//! Module state kept: `ARCH.on` (`setArch`), which buildGeo sets per build and the recipes read. It is per thread here
//! ([`set_arch`] / [`arch_on`]), so builds on different threads (the tests, a worker pool) do not see each other's.

use std::cell::Cell;
use std::sync::LazyLock;

use ngc_core::jsmath as m;
use ngc_geo::worldkit::{Col, Geo, SURF, col, shade, surf};

pub use ngc_world::rooms::hash01 as h01_raw;

type P3 = [f64; 3];

thread_local! {
    static ARCH: Cell<bool> = const { Cell::new(false) };
}
/// `setArch(on)`.
pub fn set_arch(on: bool) {
    ARCH.with(|a| a.set(on));
}
/// `ARCH.on`.
pub fn arch_on() -> bool {
    ARCH.with(|a| a.get())
}

// ------------------------------------------------------------------------------------------- the native scale refit
//
// models-audit-air goal 0 (a native departure, not a port): the houses' doors and ground-floor windows are sized from
// y 0, but their floors stand at rooms.js LIFT (0.27 m) over it, so the front door is 1.83 m clear over the floor (the
// cottage's 1.68 m) and the sills 0.68 m. With the refit on, a door's head is LIFT + 1.981 m (BS 4787's 6 ft 6 in
// leaf), its opening 0.86 m wide (the 2 ft 9 in leaf in its frame), a ground-floor sill LIFT + 0.85 m and the window's
// head no higher than the door's. Off (the default), every recipe is the exact port.

thread_local! {
    static SCALE_REFIT: Cell<bool> = const { Cell::new(false) };
}
/// Turn the native scale refit on or off (off: the exact port).
pub fn set_scale_refit(on: bool) {
    SCALE_REFIT.with(|a| a.set(on));
}
pub fn scale_refit_on() -> bool {
    SCALE_REFIT.with(|a| a.get())
}
/// rooms.js `LIFT`: the floors stand 0.27 m over the shell's y 0 (the plinth's top is 0.25)
pub const LIFT: f64 = 0.27;
/// BS 4787 (1972) door leaf height, 6 ft 6 in (copyrighted standard: the number only)
pub const DOOR_CLEAR: f64 = 1.981;
/// the opening of a 2 ft 9 in (0.838 m) external leaf in its frame
pub const DOOR_OPEN_W: f64 = 0.86;
/// a ground-floor sill over the floor (UK domestic practice 0.8-0.9 m)
pub const SILL: f64 = 0.85;
/// the cottage's eaves (the port 2.6 m: its steep roof's gutter hangs at 2.03 m, under a 2.26 m door head)
pub const COTTAGE_EAVES: f64 = 2.9;
/// `doorA`'s inset of the opening (e)
const DOOR_E: f64 = 0.008;
/// A door's head over y 0: the port's `h1`, or (refit) LIFT + 6 ft 6 in clear (doorA draws to h1 - e).
pub fn door_head(h1: f64) -> f64 {
    if scale_refit_on() { LIFT + DOOR_CLEAR + DOOR_E } else { h1 }
}
/// A door's half width about its centre (refit: the 0.86 m opening, doorA draws e inside it).
pub fn door_half_refit() -> f64 {
    DOOR_OPEN_W / 2.0 + DOOR_E
}
/// A ground-floor window's sill height and window height over y 0 (refit: the sill LIFT + 0.85, the head no higher
/// than the doors').
pub fn ground_window(y0: f64, wh: f64) -> (f64, f64) {
    if !scale_refit_on() {
        return (y0, wh);
    }
    let y = m::max(y0, LIFT + SILL);
    (y, m::min(wh, LIFT + DOOR_CLEAR - y))
}

/// `h01(seed, salt)`: a 0..1 hash of a seed and a salt (rooms.js hash01).
#[inline]
pub fn h01(seed: f64, salt: f64) -> f64 {
    h01_raw(seed, salt)
}

// ------------------------------------------------------------------------------------------- palette

/// `AC`: the architecture's colours.
pub struct Ac {
    pub glass: Col,
    pub glass_b: Col,
    pub curt: [Col; 5],
    pub net: Col,
    pub blind: Col,
    pub white: Col,
    pub cream: Col,
    pub brown: Col,
    pub black: Col,
    pub green: Col,
    pub alu: Col,
    pub gutter: Col,
    pub gutter_g: Col,
    pub sill: Col,
    pub sill_w: Col,
    pub stone: Col,
    pub flaunch: Col,
    pub pot: Col,
    pub pot2: Col,
    pub lead: Col,
    pub brass: Col,
    pub step: Col,
    pub ridge_t: Col,
    pub ridge_s: Col,
    pub fascia_w: Col,
    pub fascia_b: Col,
}

pub static AC: LazyLock<Ac> = LazyLock::new(|| {
    let g = SURF::GLASS;
    let c = |h: u32| col(h, 1.0);
    Ac {
        glass: surf(c(0x1f2a33), g),
        glass_b: surf(c(0x27323a), g),
        curt: [0x6e6458, 0x7a4e3c, 0x8e8670, 0x56604e, 0x5c4a6a].map(|h| surf(c(h), g)),
        net: surf(c(0x9a9890), g),
        blind: surf(c(0x8e8670), g),
        white: c(0xeceae2),
        cream: c(0xe2dcc6),
        brown: c(0x4a3424),
        black: c(0x222224),
        green: c(0x2f4a36),
        alu: c(0x9a9c98),
        gutter: c(0x26282a),
        gutter_g: c(0x6e7072),
        sill: c(0xa8a49a),
        sill_w: c(0xdedad0),
        stone: c(0x9a9384),
        flaunch: c(0x8e8b84),
        pot: c(0x9a5a3e),
        pot2: c(0x7a6a5a),
        lead: c(0x4a4e52),
        brass: c(0xb89a4a),
        step: c(0x9a958a),
        ridge_t: c(0x8e4a33),
        ridge_s: c(0x3d424a),
        fascia_w: c(0xe6e4dc),
        fascia_b: c(0x3a2c22),
    }
});

/// `FRAMES`.
pub fn frames() -> [Col; 8] {
    let a = &*AC;
    [a.white, a.white, a.white, a.cream, a.brown, a.black, a.green, a.alu]
}

// ------------------------------------------------------------------------------------------- helpers

/// `trim(g, fn)`: draw into `g.trim` (the detail layer) with g's transform and weathering; without a trim layer, into
/// g itself. The occlusion strength is off while drawing trim (`g.aok = 0`), as in the JS.
pub fn trim<R>(g: &mut Geo, f: impl FnOnce(&mut Geo) -> R) -> R {
    let Some(mut t) = g.trim.take() else { return f(g) };
    std::mem::swap(&mut g.p, &mut t.p);
    std::mem::swap(&mut g.c, &mut t.c);
    std::mem::swap(&mut g.sc, &mut t.sc);
    std::mem::swap(&mut g.ao, &mut t.ao);
    std::mem::swap(&mut g.tris, &mut t.tris);
    let aok = g.aok;
    g.aok = 0.0;
    let res = f(g);
    std::mem::swap(&mut g.p, &mut t.p);
    std::mem::swap(&mut g.c, &mut t.c);
    std::mem::swap(&mut g.sc, &mut t.sc);
    std::mem::swap(&mut g.ao, &mut t.ao);
    std::mem::swap(&mut g.tris, &mut t.tris);
    g.aok = aok;
    g.trim = Some(t);
    res
}

/// kit.js `Geo._ao(h)`: occlusion on the two bottom corners of the box side (or wall quad) just drawn.
/// TODO(ngc-geo): `Geo::ao_side` is private in ngc_geo::worldkit; this is the same code on the public fields.
pub fn ao(g: &mut Geo, h: f64) {
    let k = g.aok;
    if k == 0.0 || k.is_nan() {
        return;
    }
    let mm = m::round(
        255.0
            * k
            * if h < 0.6 {
                1.0
            } else if h < 1.6 {
                0.75
            } else {
                0.5
            },
    );
    let o = g.ao.len() - 6;
    let v = m::max(g.ao[o], mm);
    g.ao[o + 3] = v;
    g.ao[o + 1] = v;
    g.ao[o] = v;
}

/// `faceL(g, a, b, c, d, color, n)`: a quad in the local frame wound to face the local direction n.
pub fn face_l(g: &mut Geo, a: P3, b: P3, c: P3, d: P3, color: Col, n: P3) {
    let mm = g.m;
    let (pa, pb, pc, pd) =
        (g.at(a[0], a[1], a[2]), g.at(b[0], b[1], b[2]), g.at(c[0], c[1], c[2]), g.at(d[0], d[1], d[2]));
    g.face_w(
        pa,
        pb,
        pc,
        pd,
        color,
        mm[0] * n[0] + mm[1] * n[1] + mm[2] * n[2],
        mm[3] * n[0] + mm[4] * n[1] + mm[5] * n[2],
        mm[6] * n[0] + mm[7] * n[1] + mm[8] * n[2],
    );
}

/// `boxA(g, x0, y0, z0, x1, y1, z1, c, skip = 0, top)`: a box between two corners, no occlusion.
pub fn box_a(g: &mut Geo, x0: f64, y0: f64, z0: f64, x1: f64, y1: f64, z1: f64, c: Col, skip: u32, top: Option<Col>) {
    let k = g.aok;
    g.aok = 0.0;
    g.box_((x0 + x1) / 2.0, y0, (z0 + z1) / 2.0, x1 - x0, y1 - y0, z1 - z0, c, skip, top);
    g.aok = k;
}

/// A rectangle `{ x0, x1, y0, y1 }` (a hole in a wall).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
}

/// `wallZ(g, x0, x1, y0, y1, zf, holes, c)`: a wall on the plane z = zf with rectangular holes.
pub fn wall_z(g: &mut Geo, x0: f64, x1: f64, y0: f64, y1: f64, zf: f64, holes: &[Rect], c: Col) {
    let mut xs = vec![x0, x1];
    let mut ys = vec![y0, y1];
    for h in holes {
        for x in [h.x0, h.x1] {
            if x > x0 + 1e-3 && x < x1 - 1e-3 {
                xs.push(x);
            }
        }
        for y in [h.y0, h.y1] {
            if y > y0 + 1e-3 && y < y1 - 1e-3 {
                ys.push(y);
            }
        }
    }
    let sx = uniq_sorted(&xs);
    let sy = uniq_sorted(&ys);
    for j in 0..sy.len().saturating_sub(1) {
        for i in 0..sx.len().saturating_sub(1) {
            let (xa, xb, ya, yb) = (sx[i], sx[i + 1], sy[j], sy[j + 1]);
            let (xm, ym) = ((xa + xb) / 2.0, (ya + yb) / 2.0);
            if holes.iter().any(|h| xm > h.x0 && xm < h.x1 && ym > h.y0 && ym < h.y1) {
                continue;
            }
            g.quad([xa, ya, zf], [xb, ya, zf], [xb, yb, zf], [xa, yb, zf], c);
            if j == 0 {
                ao(g, y1 - y0);
            }
        }
    }
}

/// `[...new Set(v.map(x => Math.round(x * 1e4) / 1e4))].sort((a, b) => a - b)`.
fn uniq_sorted(v: &[f64]) -> Vec<f64> {
    let mut out: Vec<f64> = Vec::with_capacity(v.len());
    for &x in v {
        let r = m::round(x * 1e4) / 1e4;
        // Set: SameValueZero (0 and -0 are one key; the first one stays)
        if !out.iter().any(|&o| o == r || (o.is_nan() && r.is_nan())) {
            out.push(r);
        }
    }
    // a consistent comparator: any stable order of distinct values is the same
    out.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// `reveal(g, h, zf, zb, c, bottom = false)`: the faces inside a hole, from the wall face back to zb.
pub fn reveal(g: &mut Geo, h: Rect, zf: f64, zb: f64, c: Col, bottom: bool) {
    let Rect { x0, x1, y0, y1 } = h;
    let cj = shade(c, 0.9);
    face_l(g, [x0, y0, zb], [x0, y0, zf], [x0, y1, zf], [x0, y1, zb], cj, [1.0, 0.0, 0.0]);
    face_l(g, [x1, y0, zf], [x1, y0, zb], [x1, y1, zb], [x1, y1, zf], cj, [-1.0, 0.0, 0.0]);
    face_l(g, [x0, y1, zb], [x0, y1, zf], [x1, y1, zf], [x1, y1, zb], shade(c, 0.72), [0.0, -1.0, 0.0]);
    if bottom {
        face_l(g, [x0, y0, zf], [x0, y0, zb], [x1, y0, zb], [x1, y0, zf], c, [0.0, 1.0, 0.0]);
    }
}

/// `bar(g, x0, y0, x1, y1, z, zb, c)`: a flat bar in front of a plane, its face and two long sides.
fn bar(g: &mut Geo, x0: f64, y0: f64, x1: f64, y1: f64, z: f64, zb: f64, c: Col) {
    g.quad([x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z], c);
    if x1 - x0 < y1 - y0 {
        face_l(g, [x0, y0, zb], [x0, y0, z], [x0, y1, z], [x0, y1, zb], shade(c, 0.85), [-1.0, 0.0, 0.0]);
        face_l(g, [x1, y0, z], [x1, y0, zb], [x1, y1, zb], [x1, y1, z], shade(c, 0.85), [1.0, 0.0, 0.0]);
    } else {
        face_l(g, [x0, y1, z], [x1, y1, z], [x1, y1, zb], [x0, y1, zb], shade(c, 1.05), [0.0, 1.0, 0.0]);
        face_l(g, [x0, y0, zb], [x1, y0, zb], [x1, y0, z], [x0, y0, z], shade(c, 0.7), [0.0, -1.0, 0.0]);
    }
}

// ------------------------------------------------------------------------------------------- windows

/// `WD`: depths back from the wall face.
pub const WD_FR: f64 = 0.10;
pub const WD_GL: f64 = 0.13;
pub const WD_RV: f64 = 0.16;

/// windowA's options.
#[derive(Clone, Copy, Debug)]
pub struct WinOpts<'a> {
    pub wall: Col,
    pub frame: Col,
    pub style: &'a str,
    /// `bars` (None: [1, 1])
    pub bars: Option<[f64; 2]>,
    pub sill: Option<Col>,
    pub head: Option<Col>,
    /// `headH` (`|| 0.18`)
    pub head_h: f64,
    pub surround: Option<Col>,
    pub seed: f64,
}

/// `windowA(g, h, zf, o)`: a window in the hole h on the wall z = zf. Returns the glass rect.
pub fn window_a(g: &mut Geo, h: Rect, zf: f64, o: &WinOpts) -> Rect {
    let e = 0.008;
    let hh_ = Rect { x0: h.x0 + e, x1: h.x1 - e, y0: h.y0 + e, y1: h.y1 - e };
    let hr = hh_;
    let (zfr, zg, zb) = (zf - WD_FR, zf - WD_GL, zf - WD_RV);
    let (w, hh, cx) = (hr.x1 - hr.x0, hr.y1 - hr.y0, (hr.x0 + hr.x1) / 2.0);
    reveal(g, hr, zf, zb, o.wall, o.sill.is_none());
    let seed = m::to_int32(o.seed) as f64;
    let k = h01(seed, 7.0);
    let cur = AC.curt[(h01(seed, 8.0) * AC.curt.len() as f64).floor() as usize];
    let gq = |g: &mut Geo, x0: f64, y0: f64, x1: f64, y1: f64, c: Col| {
        g.quad([x0, y0, zg], [x1, y0, zg], [x1, y1, zg], [x0, y1, zg], c)
    };
    if k < 0.3 {
        gq(g, hr.x0, hr.y0, hr.x1, hr.y1, AC.glass);
    } else if k < 0.65 {
        let cw = m::min(0.3, w * 0.2);
        gq(g, hr.x0, hr.y0, hr.x0 + cw, hr.y1, cur);
        gq(g, hr.x0 + cw, hr.y0, hr.x1 - cw, hr.y1, AC.glass);
        gq(g, hr.x1 - cw, hr.y0, hr.x1, hr.y1, cur);
    } else if k < 0.85 {
        let yn = hr.y0 + hh * 0.55;
        gq(g, hr.x0, hr.y0, hr.x1, yn, AC.net);
        gq(g, hr.x0, yn, hr.x1, hr.y1, AC.glass_b);
    } else {
        let yb = hr.y1 - hh * 0.35;
        gq(g, hr.x0, hr.y0, hr.x1, yb, AC.glass);
        gq(g, hr.x0, yb, hr.x1, hr.y1, AC.blind);
    }
    if let Some(s) = o.sill {
        box_a(g, hr.x0 - 0.07, hr.y0 - 0.065, zg, hr.x1 + 0.07, hr.y0, zf + 0.06, s, 4, None);
    }
    if let Some(hd) = o.head {
        box_a(
            g,
            hr.x0 - 0.12,
            hr.y1,
            zf - 0.01,
            hr.x1 + 0.12,
            hr.y1 + crate::or(o.head_h, 0.18),
            zf + 0.02,
            hd,
            5,
            None,
        );
    }
    trim(g, |g| {
        let f = o.frame;
        let fw = if o.style == "pict" { 0.05 } else { 0.06 };
        let fb = 0.075;
        bar(g, hr.x0, hr.y0, hr.x0 + fw, hr.y1, zfr, zg, f);
        bar(g, hr.x1 - fw, hr.y0, hr.x1, hr.y1, zfr, zg, f);
        bar(g, hr.x0 + fw, hr.y1 - fw, hr.x1 - fw, hr.y1, zfr, zg, f);
        bar(g, hr.x0 + fw, hr.y0, hr.x1 - fw, hr.y0 + fb, zfr, zg, f);
        let zbar = zg + 0.022;
        let (gx0, gx1, gy0, gy1) = (hr.x0 + fw, hr.x1 - fw, hr.y0 + fb, hr.y1 - fw);
        let [nx, ny] = o.bars.unwrap_or([1.0, 1.0]);
        if o.style == "sash" {
            let ym = (gy0 + gy1) / 2.0 + 0.03;
            bar(g, gx0, ym - 0.03, gx1, ym + 0.03, zfr - 0.005, zg, f);
            bar(g, gx0, ym + 0.03, gx0 + 0.035, gy1, zfr - 0.01, zg, f);
            bar(g, gx1 - 0.035, ym + 0.03, gx1, gy1, zfr - 0.01, zg, f);
            let mut i = 1.0;
            while i < nx {
                let x = gx0 + (gx1 - gx0) * i / nx;
                bar(g, x - 0.014, gy0, x + 0.014, ym - 0.03, zbar, zg, f);
                bar(g, x - 0.014, ym + 0.03, x + 0.014, gy1, zbar, zg, f);
                i += 1.0;
            }
            for (a, b) in [(gy0, ym - 0.03), (ym + 0.03, gy1)] {
                let mut j = 1.0;
                while j < ny {
                    let y = a + (b - a) * j / ny;
                    bar(g, gx0, y - 0.013, gx1, y + 0.013, zbar, zg, f);
                    j += 1.0;
                }
            }
        } else if o.style == "pict" {
            let yt = gy1 - m::min(0.38, (gy1 - gy0) * 0.28);
            bar(g, gx0, yt - 0.03, gx1, yt + 0.03, zfr, zg, f);
            if w > 1.1 {
                let x = cx;
                bar(g, x - 0.03, yt + 0.03, x + 0.03, gy1, zfr, zg, f);
            }
        } else {
            let nm = if o.style == "cot" {
                m::max(2.0, nx)
            } else if w > 0.9 {
                2.0
            } else {
                1.0
            };
            let mut i = 1.0;
            while i < nm {
                let x = gx0 + (gx1 - gx0) * i / nm;
                bar(g, x - 0.035, gy0, x + 0.035, gy1, zfr, zg, f);
                i += 1.0;
            }
            if o.style != "cot" && hh > 1.0 {
                let yt = gy1 - 0.34;
                bar(g, gx0, yt - 0.03, gx1, yt + 0.03, zfr, zg, f);
            }
            if o.style == "cot" {
                let mut j = 1.0;
                while j < ny {
                    let y = gy0 + (gy1 - gy0) * j / ny;
                    bar(g, gx0, y - 0.013, gx1, y + 0.013, zbar, zg, f);
                    j += 1.0;
                }
            }
        }
        if let Some(s) = o.surround {
            let (sw, zs) = (0.13, zf + 0.03);
            let has_sill = o.sill.is_some();
            bar(g, hr.x0 - sw, hr.y0 - if has_sill { 0.0 } else { sw }, hr.x0, hr.y1 + sw, zs, zf, s);
            bar(g, hr.x1, hr.y0 - if has_sill { 0.0 } else { sw }, hr.x1 + sw, hr.y1 + sw, zs, zf, s);
            bar(g, hr.x0, hr.y1, hr.x1, hr.y1 + sw, zs, zf, s);
            if !has_sill {
                bar(g, hr.x0, hr.y0 - sw, hr.x1, hr.y0, zs, zf, s);
            }
        }
    });
    hr
}

// ------------------------------------------------------------------------------------------- doors

/// doorA's options (`{ wall, leaf, frame, kind, fan, arch, step, hingeR }`).
#[derive(Clone, Copy, Debug)]
pub struct DoorOpts<'a> {
    pub wall: Col,
    pub leaf: Col,
    /// `o.frame || AC.WHITE`
    pub frame: Option<Col>,
    /// `o.kind || 'panel'`
    pub kind: &'a str,
    /// `o.fan || 0`
    pub fan: f64,
    pub arch: Option<Col>,
    /// `o.step !== false`
    pub step: bool,
    pub hinge_r: bool,
}

/// `doorA(g, x0, x1, h1, zf, o)`: a door in the gap x0..x1 from the plinth top to h1 on the wall z = zf.
pub fn door_a(g: &mut Geo, x0: f64, x1: f64, h1: f64, zf: f64, o: &DoorOpts) {
    let e = 0.008;
    let (xx0, xx1, yy0, yy1, zl, zb) = (x0 + e, x1 - e, 0.25, h1 - e, zf - 0.09, zf - 0.12);
    let (w, cx) = (xx1 - xx0, (xx0 + xx1) / 2.0);
    reveal(g, Rect { x0: xx0, x1: xx1, y0: yy0, y1: yy1 }, zf, zb, o.wall, false);
    let fan = crate::or(o.fan, 0.0);
    let yl = yy1 - fan;
    let leaf = o.leaf;
    let kind = if o.kind.is_empty() { "panel" } else { o.kind };
    g.quad([xx0, yy0, zl], [xx1, yy0, zl], [xx1, yl, zl], [xx0, yl, zl], leaf);
    if fan > 0.0 {
        g.quad([xx0, yl, zl - 0.01], [xx1, yl, zl - 0.01], [xx1, yy1, zl - 0.01], [xx0, yy1, zl - 0.01], AC.glass);
    }
    if o.step {
        box_a(g, cx - (w + 0.6) / 2.0, -0.18, zf + 0.05, cx + (w + 0.6) / 2.0, 0.0, zf + 0.85, AC.step, 1, None);
    }
    trim(g, |g| {
        let f = o.frame.unwrap_or(AC.white);
        let (fw, zf2) = (0.055, zl + 0.035);
        bar(g, xx0, yy0, xx0 + fw, yy1, zf2, zl, f);
        bar(g, xx1 - fw, yy0, xx1, yy1, zf2, zl, f);
        bar(g, xx0 + fw, yy1 - fw, xx1 - fw, yy1, zf2, zl, f);
        if fan > 0.0 {
            bar(g, xx0 + fw, yl - 0.035, xx1 - fw, yl + 0.035, zf2, zl, f);
        }
        let (lx0, lx1) = (xx0 + fw, xx1 - fw);
        let ly1 = if fan > 0.0 { yl - 0.035 } else { yy1 - fw };
        let zp = zl + 0.016;
        let pc = shade(leaf, 1.12);
        if kind == "panel" {
            let rows = if ly1 - yy0 > 1.7 { 3 } else { 2 };
            let (mx, my) = (0.12, 0.12);
            let pw = (lx1 - lx0 - mx * 3.0) / 2.0;
            let mut y = yy0 + my + 0.06;
            for j in 0..rows {
                let hh = if rows == 3 {
                    [0.55, 0.5, 0.6][j] * (ly1 - yy0 - my * 4.0 - 0.06) / 1.65
                } else {
                    (ly1 - yy0 - my * 3.0 - 0.06) / 2.0
                };
                for i in 0..2 {
                    let px = lx0 + mx + i as f64 * (pw + mx);
                    bar(g, px, y, px + pw, y + hh, zp, zl, pc);
                }
                y += hh + my;
            }
        } else if kind == "glazed" {
            let yr = yy0 + (ly1 - yy0) * 0.48;
            g.quad(
                [lx0 + 0.1, yr + 0.08, zl + 0.004],
                [lx1 - 0.1, yr + 0.08, zl + 0.004],
                [lx1 - 0.1, ly1 - 0.1, zl + 0.004],
                [lx0 + 0.1, ly1 - 0.1, zl + 0.004],
                AC.glass_b,
            );
            bar(g, lx0 + 0.1, yy0 + 0.15, lx1 - 0.1, yr - 0.05, zp, zl, pc);
        } else if kind == "ledged" {
            for y in [yy0 + 0.25, (yy0 + ly1) / 2.0, ly1 - 0.25] {
                bar(g, lx0, y - 0.07, lx1, y + 0.07, zp, zl, shade(leaf, 0.9));
            }
        }
        let hw = if kind == "ledged" { AC.black } else { AC.brass };
        let hx = cx + (if o.hinge_r { -1.0 } else { 1.0 }) * (w / 2.0 - 0.16);
        bar(g, hx - 0.025, yy0 + 0.92, hx + 0.025, yy0 + 0.98, zl + 0.05, zl, hw);
        if kind != "ledged" {
            bar(g, cx - 0.14, yy0 + 0.78, cx + 0.14, yy0 + 0.83, zl + 0.022, zl, hw);
        }
        if let Some(s) = o.arch {
            let (sw, zs) = (0.11, zf + 0.03);
            bar(g, xx0 - sw, yy0, xx0, yy1 + sw, zs, zf, s);
            bar(g, xx1, yy0, xx1 + sw, yy1 + sw, zs, zf, s);
            bar(g, xx0, yy1, xx1, yy1 + sw, zs, zf, s);
        }
    });
}

/// `doorHood(g, x, y, zf, w, kind, c, roofC)`: a flat hood on brackets or a small gabled canopy over a door.
pub fn door_hood(g: &mut Geo, x: f64, y: f64, zf: f64, w: f64, kind: &str, c: Col, roof_c: Option<Col>) {
    if kind == "gable" {
        let (hw, dep, rise) = (w / 2.0 + 0.25, 0.75, 0.45);
        let rc = roof_c.expect("a gabled hood has a roof colour");
        box_a(g, x - hw, y, zf, x + hw, y + 0.08, zf + dep, c, 0, None);
        face_l(
            g,
            [x - hw - 0.04, y + 0.08, zf + dep + 0.04],
            [x, y + 0.08 + rise, zf + dep + 0.04],
            [x, y + 0.08 + rise, zf],
            [x - hw - 0.04, y + 0.08, zf],
            rc,
            [-rise, hw, 0.0],
        );
        face_l(
            g,
            [x + hw + 0.04, y + 0.08, zf + dep + 0.04],
            [x + hw + 0.04, y + 0.08, zf],
            [x, y + 0.08 + rise, zf],
            [x, y + 0.08 + rise, zf + dep + 0.04],
            rc,
            [rise, hw, 0.0],
        );
        g.tri([x - hw, y + 0.08, zf + dep], [x + hw, y + 0.08, zf + dep], [x, y + 0.08 + rise - 0.03, zf + dep], c);
    } else {
        box_a(g, x - w / 2.0 - 0.2, y, zf, x + w / 2.0 + 0.2, y + 0.12, zf + 0.6, c, 4, None);
        box_a(
            g,
            x - w / 2.0 - 0.22,
            y + 0.12,
            zf,
            x + w / 2.0 + 0.22,
            y + 0.16,
            zf + 0.64,
            roof_c.unwrap_or(AC.lead),
            4,
            None,
        );
    }
    trim(g, |g| {
        for s in [-1.0, 1.0] {
            let bx = x + s * (w / 2.0 + 0.05);
            face_l(
                g,
                [bx - 0.04, y, zf],
                [bx - 0.04, y, zf + 0.5],
                [bx - 0.04, y - 0.4, zf],
                [bx - 0.04, y - 0.4, zf],
                c,
                [-1.0, 0.0, 0.0],
            );
            face_l(
                g,
                [bx + 0.04, y, zf + 0.5],
                [bx + 0.04, y, zf],
                [bx + 0.04, y - 0.4, zf],
                [bx + 0.04, y - 0.4, zf],
                c,
                [1.0, 0.0, 0.0],
            );
            box_a(g, bx - 0.04, y - 0.05, zf, bx + 0.04, y, zf + 0.5, c, 4, None);
        }
    });
}

// ------------------------------------------------------------------------------------------- roofs

/// `opt.gutter`: false (none), a colour, or the default.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Gutter {
    #[default]
    Default,
    Off,
    Col(Col),
}

/// roofGable's / roofHip's options.
#[derive(Clone, Debug, Default)]
pub struct RoofOpts {
    /// verge overhang per side [-x, +x] (None: [o, o])
    pub ov: Option<[f64; 2]>,
    pub fascia: Option<Col>,
    pub ridge: Option<Col>,
    pub gutter: Gutter,
    /// `opt.pipes !== false`
    pub no_pipes: bool,
    /// `opt.verge !== false`
    pub no_verge: bool,
    pub barge: Option<Col>,
    pub pipe_x: Option<Vec<f64>>,
}

/// `roofGable(g, x, y0, z, w, d, h, roofC, gableC, o = 0.35, opt)`: kit.js's gable planes plus fascias, bargeboards,
/// ridge tiles and (trim) gutters with downpipes.
pub fn roof_gable(
    g: &mut Geo,
    x: f64,
    y0: f64,
    z: f64,
    w: f64,
    d: f64,
    h: f64,
    roof_c: Col,
    gable_c: Option<Col>,
    o: f64,
    opt: &RoofOpts,
) {
    let [ovl, ovr] = opt.ov.unwrap_or([o, o]);
    let (x0, x1, z0, z1, yr) = (x - w / 2.0 - ovl, x + w / 2.0 + ovr, z - d / 2.0 - o, z + d / 2.0 + o, y0 + h);
    let ye = y0 - o * h / (d / 2.0);
    let ys = ye - 0.12;
    g.quad([x0, ye, z1], [x1, ye, z1], [x1, yr, z], [x0, yr, z], roof_c);
    g.quad([x1, ye, z0], [x0, ye, z0], [x0, yr, z], [x1, yr, z], roof_c);
    {
        let sc = shade(roof_c, 0.55);
        let (gx0, gx1) = (x - w / 2.0, x + w / 2.0);
        let sof = |g: &mut Geo, xa: f64, xb: f64, za: f64, zb: f64| {
            if xb - xa > 1e-3 && zb - za > 1e-3 {
                g.quad([xa, ys, zb], [xa, ys, za], [xb, ys, za], [xb, ys, zb], sc);
            }
        };
        sof(g, x0, x1, z1 - o, z1);
        sof(g, x0, x1, z0, z0 + o);
        sof(g, x0, gx0, z0 + o, z1 - o);
        sof(g, gx1, x1, z0 + o, z1 - o);
    }
    if let Some(gc) = gable_c {
        let (gx0, gx1) = (x - w / 2.0, x + w / 2.0);
        g.tri([gx1, y0, z + d / 2.0], [gx1, y0, z - d / 2.0], [gx1, yr - 0.02, z], gc);
        g.tri([gx0, y0, z - d / 2.0], [gx0, y0, z + d / 2.0], [gx0, yr - 0.02, z], gc);
    }
    let fc = opt.fascia.unwrap_or(AC.fascia_w);
    let rc = opt.ridge.unwrap_or_else(|| shade(roof_c, 0.8));
    let t = 0.06;
    for s in [1.0, -1.0] {
        let zz = if s > 0.0 { z1 } else { z0 };
        face_l(g, [x0, ys, zz], [x1, ys, zz], [x1, ye + t, zz], [x0, ye + t, zz], fc, [0.0, 0.0, s]);
    }
    let slope = |zz: f64| ye + (yr - ye) * (1.0 - (zz - z).abs() / (d / 2.0 + o));
    if !opt.no_verge {
        for sx in [1.0, -1.0] {
            let xx = if sx > 0.0 { x1 } else { x0 };
            let vb = opt.barge.unwrap_or(fc);
            for sz in [1.0, -1.0] {
                let za = z;
                let zb = if sz > 0.0 { z1 } else { z0 };
                face_l(
                    g,
                    [xx, slope(za) + t, za],
                    [xx, slope(zb) + t, zb],
                    [xx, slope(zb) - 0.2, zb],
                    [xx, slope(za) - 0.2, za],
                    vb,
                    [sx, 0.0, 0.0],
                );
                face_l(
                    g,
                    [xx, slope(za) - 0.2, za],
                    [xx, slope(zb) - 0.2, zb],
                    [xx - sx * 0.05, slope(zb) - 0.2, zb],
                    [xx - sx * 0.05, slope(za) - 0.2, za],
                    shade(vb, 0.7),
                    [0.0, -1.0, 0.0],
                );
            }
        }
    }
    let (rw, rh) = (0.15, 0.11);
    face_l(
        g,
        [x0, yr - 0.03, z + rw],
        [x1, yr - 0.03, z + rw],
        [x1, yr + rh, z + rw * 0.45],
        [x0, yr + rh, z + rw * 0.45],
        rc,
        [0.0, 0.6, 1.0],
    );
    face_l(
        g,
        [x0, yr + rh, z - rw * 0.45],
        [x1, yr + rh, z - rw * 0.45],
        [x1, yr - 0.03, z - rw],
        [x0, yr - 0.03, z - rw],
        rc,
        [0.0, 0.6, -1.0],
    );
    g.quad(
        [x0, yr + rh, z + rw * 0.45],
        [x1, yr + rh, z + rw * 0.45],
        [x1, yr + rh, z - rw * 0.45],
        [x0, yr + rh, z - rw * 0.45],
        shade(rc, 1.08),
    );
    for sx in [1.0, -1.0] {
        let xx = if sx > 0.0 { x1 } else { x0 };
        face_l(
            g,
            [xx, yr - 0.03, z + rw],
            [xx, yr + rh, z + rw * 0.45],
            [xx, yr + rh, z - rw * 0.45],
            [xx, yr - 0.03, z - rw],
            rc,
            [sx, 0.0, 0.0],
        );
    }
    if opt.gutter != Gutter::Off {
        trim(g, |g| {
            let gc = match opt.gutter {
                Gutter::Col(c) => c,
                _ => AC.gutter,
            };
            for s in [1.0, -1.0] {
                let zz = if s > 0.0 { z1 } else { z0 };
                let zo = zz + s * 0.12;
                box_a(
                    g,
                    x0,
                    ys - 0.02,
                    m::min(zz, zo),
                    x1,
                    ys + 0.09,
                    m::max(zz, zo),
                    gc,
                    if s > 0.0 { 4 } else { 8 },
                    None,
                );
                if !opt.no_pipes {
                    let default_px = [1.0, -1.0];
                    let pxs: &[f64] = opt.pipe_x.as_deref().unwrap_or(&default_px);
                    for &sx in pxs {
                        let px = sx * (w / 2.0 - 0.18) + x;
                        let zw = if s > 0.0 { z + d / 2.0 } else { z - d / 2.0 };
                        let zp = zw + s * 0.07;
                        g.strut([px, ys - 0.02, zz + s * 0.06], [px, ys - 0.35, zp], 0.075, gc);
                        box_a(
                            g,
                            px - 0.035,
                            0.12,
                            m::min(zp - 0.035, zp + 0.035),
                            px + 0.035,
                            ys - 0.35,
                            m::max(zp - 0.035, zp + 0.035),
                            gc,
                            3,
                            None,
                        );
                        box_a(
                            g,
                            px - 0.04,
                            0.0,
                            m::min(zp - 0.04, zp + s * 0.16),
                            px + 0.04,
                            0.12,
                            m::max(zp - 0.04, zp + s * 0.16),
                            gc,
                            1,
                            None,
                        );
                        let mut yb = 1.4;
                        while yb < ys - 0.5 {
                            box_a(
                                g,
                                px - 0.05,
                                yb,
                                m::min(zw, zp + s * 0.045),
                                px + 0.05,
                                yb + 0.05,
                                m::max(zw, zp + s * 0.045),
                                gc,
                                0,
                                None,
                            );
                            yb += 1.8;
                        }
                    }
                }
            }
        });
    }
}

/// `roofHip(g, x, y0, z, w, d, h, roofC, o = 0.35, opt)`: kit.js's hip with soffits, fascias, hip and ridge tiles,
/// (trim) gutters all round and two downpipes.
pub fn roof_hip(g: &mut Geo, x: f64, y0: f64, z: f64, w: f64, d: f64, h: f64, roof_c: Col, o: f64, opt: &RoofOpts) {
    g.hip(x, y0, z, w, d, h, roof_c, o);
    let (x0, x1, z0, z1, yr, ye) =
        (x - w / 2.0 - o, x + w / 2.0 + o, z - d / 2.0 - o, z + d / 2.0 + o, y0 + h, y0 - o * 0.5);
    let rh = m::max(0.0, (w - d) / 2.0);
    let fc = opt.fascia.unwrap_or(AC.fascia_w);
    let rc = opt.ridge.unwrap_or_else(|| shade(roof_c, 0.8));
    let ys = ye - 0.14;
    let sc = shade(roof_c, 0.55);
    let (gx0, gx1, gz0, gz1) = (x - w / 2.0, x + w / 2.0, z - d / 2.0, z + d / 2.0);
    for [a, b, c, e] in [[x0, gz1, x1, z1], [x0, z0, x1, gz0], [x0, gz0, gx0, gz1], [gx1, gz0, x1, gz1]] {
        g.quad([a, ys, e], [a, ys, b], [c, ys, b], [c, ys, e], sc);
    }
    face_l(g, [x0, ys, z1], [x1, ys, z1], [x1, ye + 0.05, z1], [x0, ye + 0.05, z1], fc, [0.0, 0.0, 1.0]);
    face_l(g, [x0, ys, z0], [x1, ys, z0], [x1, ye + 0.05, z0], [x0, ye + 0.05, z0], fc, [0.0, 0.0, -1.0]);
    face_l(g, [x0, ys, z0], [x0, ys, z1], [x0, ye + 0.05, z1], [x0, ye + 0.05, z0], fc, [-1.0, 0.0, 0.0]);
    face_l(g, [x1, ys, z0], [x1, ys, z1], [x1, ye + 0.05, z1], [x1, ye + 0.05, z0], fc, [1.0, 0.0, 0.0]);
    let ra = [x - rh, yr + 0.04, z];
    let rb = [x + rh, yr + 0.04, z];
    if rh > 0.05 {
        g.strut(ra, rb, 0.2, rc);
    }
    for (c, r) in
        [([x0, ye + 0.04, z0], ra), ([x0, ye + 0.04, z1], ra), ([x1, ye + 0.04, z0], rb), ([x1, ye + 0.04, z1], rb)]
    {
        g.strut(c, r, 0.16, rc);
    }
    if opt.gutter != Gutter::Off {
        trim(g, |g| {
            let gc = match opt.gutter {
                Gutter::Col(c) => c,
                _ => AC.gutter,
            };
            box_a(g, x0, ys - 0.02, z1, x1, ys + 0.09, z1 + 0.12, gc, 4, None);
            box_a(g, x0, ys - 0.02, z0 - 0.12, x1, ys + 0.09, z0, gc, 8, None);
            box_a(g, x0 - 0.12, ys - 0.02, z0, x0, ys + 0.09, z1, gc, 32, None);
            box_a(g, x1, ys - 0.02, z0, x1 + 0.12, ys + 0.09, z1, gc, 16, None);
            for (px, pz, s) in
                [(x - w / 2.0 + 0.18, z + d / 2.0 + 0.07, 1.0), (x + w / 2.0 - 0.18, z - d / 2.0 - 0.07, -1.0)]
            {
                g.strut([px, ys - 0.02, pz + s * (o - 0.01)], [px, ys - 0.35, pz], 0.075, gc);
                box_a(g, px - 0.035, 0.12, pz - 0.035, px + 0.035, ys - 0.35, pz + 0.035, gc, 3, None);
                box_a(
                    g,
                    px - 0.04,
                    0.0,
                    m::min(pz - 0.04, pz + s * 0.16),
                    px + 0.04,
                    0.12,
                    m::max(pz - 0.04, pz + s * 0.16),
                    gc,
                    1,
                    None,
                );
            }
        });
    }
}

// ------------------------------------------------------------------------------------------- chimneys

/// `stackA(g, x, y0, z, top, c, n = 2, w = 0.82, dd = 0.58, potC = AC.POT)`: a chimney stack; returns the smoke point.
pub fn stack_a(g: &mut Geo, x: f64, y0: f64, z: f64, top: f64, c: Col, n: usize, w: f64, dd: f64, pot_c: Col) -> P3 {
    box_a(g, x - w / 2.0, y0, z - dd / 2.0, x + w / 2.0, top - 0.3, z + dd / 2.0, c, 1, None);
    box_a(
        g,
        x - w / 2.0 - 0.05,
        top - 0.3,
        z - dd / 2.0 - 0.05,
        x + w / 2.0 + 0.05,
        top - 0.22,
        z + dd / 2.0 + 0.05,
        shade(c, 0.92),
        0,
        None,
    );
    box_a(g, x - w / 2.0, top - 0.22, z - dd / 2.0, x + w / 2.0, top - 0.1, z + dd / 2.0, c, 1, None);
    box_a(
        g,
        x - w / 2.0 - 0.06,
        top - 0.1,
        z - dd / 2.0 - 0.06,
        x + w / 2.0 + 0.06,
        top - 0.03,
        z + dd / 2.0 + 0.06,
        shade(c, 0.9),
        0,
        None,
    );
    g.push(x, top - 0.03, z, 0.0, 0.0, 0.0, 1.0);
    g.pyramid(0.0, 0.0, 0.0, w + 0.02, dd + 0.02, 0.1, AC.flaunch);
    g.pop();
    for i in 0..n {
        let px = x + if n == 1 { 0.0 } else { (i as f64 / (n - 1) as f64 - 0.5) * (w - 0.3) };
        let ph = 0.42 + 0.12 * ((i * 7 + 3) % 3) as f64 / 2.0;
        g.cyl(px, top, z, 0.12, ph, 8, pot_c, 0, 0.1, None);
        g.cyl(px, top + ph, z, 0.125, 0.06, 8, shade(pot_c, 0.85), 2, 0.125, Some(AC.black));
    }
    [x, top + 0.6, z]
}

// ------------------------------------------------------------------------------------------- facades

/// One window place from [`row_pos`]: the hole and its floor / index / centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Win {
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub f: usize,
    pub i: usize,
    pub cx: f64,
}

impl Win {
    pub fn rect(&self) -> Rect {
        Rect { x0: self.x0, x1: self.x1, y0: self.y0, y1: self.y1 }
    }
}

/// rowPos's options (`{ spacing, w, h, sill, skip }`; 0 means the default, as `||` reads it).
#[derive(Clone, Copy, Debug, Default)]
pub struct RowOpts {
    pub spacing: f64,
    pub w: f64,
    pub h: f64,
    pub sill: f64,
    pub skip: Option<f64>,
}

/// `rowPos(x0, x1, floors, fh, opt)`: the window rows as rooms.js cuts them.
pub fn row_pos(x0: f64, x1: f64, floors: usize, fh: f64, opt: &RowOpts) -> Vec<Win> {
    let n = m::max(1.0, ((x1 - x0) / crate::or(opt.spacing, 2.7)).floor());
    let (ww, wh) = (crate::or(opt.w, 1.0), crate::or(opt.h, 1.25));
    let mut out = Vec::new();
    for f in 0..floors {
        let mut i = 0.0;
        while i < n {
            let cx = x0 + (i + 0.5) * (x1 - x0) / n;
            if let Some(sk) = opt.skip
                && f == 0
                && (cx - sk).abs() < 1.3
            {
                i += 1.0;
                continue;
            }
            let y0 = f as f64 * fh + crate::or(opt.sill, 0.95);
            let (y0, wh) = if f == 0 { ground_window(y0, wh) } else { (y0, wh) };
            out.push(Win { x0: cx - ww / 2.0, x1: cx + ww / 2.0, y0, y1: y0 + wh, f, i: i as usize, cx });
            i += 1.0;
        }
    }
    out
}

/// A door in a facade (`{ x0, x1, h1, leaf, kind, fan, hingeR }`).
#[derive(Clone, Copy, Debug)]
pub struct DoorSpec<'a> {
    pub x0: f64,
    pub x1: f64,
    pub h1: f64,
    pub leaf: Col,
    pub kind: &'a str,
    pub fan: f64,
    pub hinge_r: bool,
}

/// `facade(g, x0, x1, yb, yt, zf, wins, doors, wallC, st, seed)`: a wall with its openings, the windows, the doors.
pub fn facade(
    g: &mut Geo,
    x0: f64,
    x1: f64,
    yb: f64,
    yt: f64,
    zf: f64,
    wins: &[Win],
    doors: &[DoorSpec],
    wall_c: Col,
    st: &Style,
    seed: f64,
) {
    let mut holes: Vec<Rect> =
        wins.iter().map(|h| Rect { x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: h.y0 + 0.008, y1: h.y1 - 0.008 }).collect();
    for d in doors {
        holes.push(Rect { x0: d.x0 + 0.008, x1: d.x1 - 0.008, y0: 0.25, y1: d.h1 - 0.008 });
    }
    wall_z(g, x0, x1, yb, yt, zf, &holes, wall_c);
    for (k, h) in wins.iter().enumerate() {
        window_a(
            g,
            h.rect(),
            zf,
            &WinOpts {
                wall: wall_c,
                frame: st.frame,
                style: st.win,
                bars: Some(st.bars),
                sill: Some(st.sill),
                head: st.head,
                head_h: st.head_h,
                surround: st.surround,
                seed: m::to_int32(seed) as f64 + k as f64 * 131.0 + m::round(zf * 10.0),
            },
        );
    }
    for d in doors {
        door_a(
            g,
            d.x0,
            d.x1,
            d.h1,
            zf,
            &DoorOpts {
                wall: wall_c,
                leaf: d.leaf,
                frame: Some(st.frame),
                kind: d.kind,
                fan: d.fan,
                arch: st.door_arch,
                step: true,
                hinge_r: d.hinge_r,
            },
        );
    }
}

/// A building's style (`styleOf`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub win: &'static str,
    pub frame: Col,
    pub bars: [f64; 2],
    pub sill: Col,
    pub head: Option<Col>,
    pub head_h: f64,
    pub surround: Option<Col>,
    pub fascia: Col,
    pub gutter: Col,
    pub quoins: Option<Col>,
    pub band: bool,
    pub door_arch: Option<Col>,
    pub hood: Option<&'static str>,
}

/// `styleOf(seed, wallC, kind = 'house')`.
pub fn style_of(seed: f64, wall_c: Col, kind: &str) -> Style {
    let (a, b, c) = (h01(seed, 31.0), h01(seed, 32.0), h01(seed, 33.0));
    let stone = wall_c.s == SURF::STONE;
    let brick = wall_c.s == SURF::BRICK;
    let win = if kind == "cottage" {
        if a < 0.6 { "cot" } else { "case" }
    } else if kind == "terrace" {
        if a < 0.65 {
            "sash"
        } else if a < 0.85 {
            "pict"
        } else {
            "case"
        }
    } else if a < 0.35 {
        "sash"
    } else if a < 0.7 {
        "case"
    } else {
        "pict"
    };
    let frame = if win == "pict" {
        if b < 0.5 {
            AC.brown
        } else if b < 0.75 {
            AC.alu
        } else {
            AC.white
        }
    } else if kind == "cottage" && b < 0.25 {
        AC.black
    } else if b < 0.1 {
        AC.green
    } else if b < 0.18 {
        AC.cream
    } else {
        AC.white
    };
    let bars = if win == "sash" {
        if c < 0.5 { [2.0, 2.0] } else { [1.0, 1.0] }
    } else if win == "cot" {
        [2.0, 3.0]
    } else {
        [1.0, 1.0]
    };
    let sill = if stone {
        AC.stone
    } else if brick {
        if c < 0.5 { AC.sill } else { AC.stone }
    } else if c < 0.5 {
        AC.sill
    } else if c < 0.8 {
        AC.sill_w
    } else {
        shade(wall_c, 0.85)
    };
    let head = if stone && kind != "chapel" {
        Some(shade(AC.stone, 1.05))
    } else if brick && c < 0.6 {
        Some(shade(wall_c, 0.85))
    } else {
        None
    };
    let surround = if !stone && !brick && kind == "terrace" && b > 0.55 {
        Some(if b > 0.8 { AC.cream } else { AC.white })
    } else {
        None
    };
    let dark = h01(seed, 34.0) < 0.35;
    Style {
        win,
        frame,
        bars,
        sill,
        head,
        head_h: if stone { 0.2 } else { 0.075 },
        surround,
        fascia: if dark { AC.fascia_b } else { AC.fascia_w },
        gutter: if h01(seed, 35.0) < 0.7 { AC.gutter } else { AC.gutter_g },
        quoins: if stone || (!brick && h01(seed, 36.0) < 0.3) {
            Some(if stone { shade(AC.stone, 1.1) } else { AC.cream })
        } else {
            None
        },
        band: !stone && h01(seed, 37.0) < 0.35,
        door_arch: if !stone && h01(seed, 38.0) < 0.5 { Some(surround.unwrap_or(AC.white)) } else { None },
        hood: if h01(seed, 39.0) < 0.35 {
            Some("flat")
        } else if h01(seed, 39.0) < 0.55 {
            Some("gable")
        } else {
            None
        },
    }
}

/// `quoins(g, x, zf, sx, y0, y1, c)`: dressed corner blocks up a corner (trim layer).
pub fn quoins(g: &mut Geo, x: f64, zf: f64, sx: f64, y0: f64, y1: f64, c: Col) {
    trim(g, |g| {
        let mut k = 0usize;
        let mut y = y0;
        while y + 0.28 <= y1 {
            let lf = if k % 2 == 1 { 0.25 } else { 0.45 };
            let ls = if k % 2 == 1 { 0.45 } else { 0.25 };
            let xa = if sx > 0.0 { x - lf } else { x };
            let xb = if sx > 0.0 { x + 0.02 } else { x + lf };
            box_a(
                g,
                m::min(xa, xb),
                y,
                zf - 0.001,
                m::max(xa, xb),
                y + 0.28,
                zf + 0.02,
                c,
                1 | 4 | if sx > 0.0 { 32 } else { 16 },
                None,
            );
            box_a(
                g,
                if sx > 0.0 { x } else { x - 0.02 },
                y,
                zf - ls,
                if sx > 0.0 { x + 0.02 } else { x },
                y + 0.28,
                zf,
                c,
                1 | 8 | if sx > 0.0 { 16 } else { 32 },
                None,
            );
            y += 0.3;
            k += 1;
        }
    });
}

/// Run `f` with the native scale refit on (and put the switch back as it was).
pub fn with_scale_refit<T>(f: impl FnOnce() -> T) -> T {
    let was = scale_refit_on();
    set_scale_refit(true);
    let out = f();
    set_scale_refit(was);
    out
}
