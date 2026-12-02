//! `game/js/world/townkit.js`: the second batch of 1980 kit (the pub, the village school, the chapel, street
//! furniture, parked 1980 cars by kind, the harbour, the farmyard) and the damaged / ruined state of every building,
//! on kit.js's `Geo`. `bldDims` is `ngc_world::chunkgen::bld_dims` (the damage model and the colliders use it too).

use std::f64::consts::PI;
use std::sync::LazyLock;

use ngc_core::jsmath as m;
use ngc_geo::worldkit::{Col, Geo, col, mixc, shade};
use ngc_world::chunkgen::bld_dims;
use ngc_world::layout::Item;

use crate::Rng;
use crate::models::pal;

/// townkit.js's own colours (models.js's C repeated there, and its own).
pub struct Tc {
    pub glass: Col,
    pub frame: Col,
    pub dark: Col,
    pub metal: Col,
    pub wood2: Col,
    pub step: Col,
    pub red: Col,
    pub white: Col,
    pub black: Col,
    pub yellow: Col,
    pub glass2: Col,
    pub cream: Col,
    pub conc: Col,
    pub conc2: Col,
    pub tarmac: Col,
    pub char_: Col,
    pub char2: Col,
    pub soot: Col,
    pub ash: Col,
}

pub static T: LazyLock<Tc> = LazyLock::new(|| {
    let c = |h: u32| col(h, 1.0);
    Tc {
        glass: c(0x2b3846),
        frame: c(0xeceae2),
        dark: c(0x2a2a2a),
        metal: c(0x7c8186),
        wood2: c(0x8a6a48),
        step: c(0x9a958a),
        red: c(0xa8281e),
        white: c(0xeeeeea),
        black: c(0x1c1c1e),
        yellow: c(0xd9b23a),
        glass2: c(0x3d4e5c),
        cream: c(0xe8dfc0),
        conc: c(0xa8a49a),
        conc2: c(0x8e8b84),
        tarmac: c(0x3e3f42),
        char_: c(0x2a2622),
        char2: c(0x3c3630),
        soot: c(0x1e1c1a),
        ash: c(0x6a645a),
    }
});

#[inline]
fn c(h: u32) -> Col {
    col(h, 1.0)
}
#[inline]
fn pick_col(r: &mut Rng, a: &[u32]) -> Col {
    c(r.pick(a))
}

/// `paneWin(g, cx, y0, zf, w, h, nx = 2, ny = 2, frame = FRAME)`: a window with glazing bars.
pub fn pane_win(g: &mut Geo, cx: f64, y0: f64, zf: f64, w: f64, h: f64, nx: usize, ny: usize, frame: Option<Col>) {
    let frame = frame.unwrap_or(T.frame);
    g.quad(
        [cx - w / 2.0 - 0.1, y0 - 0.1, zf + 0.03],
        [cx + w / 2.0 + 0.1, y0 - 0.1, zf + 0.03],
        [cx + w / 2.0 + 0.1, y0 + h + 0.1, zf + 0.03],
        [cx - w / 2.0 - 0.1, y0 + h + 0.1, zf + 0.03],
        frame,
    );
    g.quad(
        [cx - w / 2.0, y0, zf + 0.06],
        [cx + w / 2.0, y0, zf + 0.06],
        [cx + w / 2.0, y0 + h, zf + 0.06],
        [cx - w / 2.0, y0 + h, zf + 0.06],
        T.glass,
    );
    for i in 1..nx {
        let x = cx - w / 2.0 + i as f64 * w / nx as f64;
        g.quad(
            [x - 0.025, y0, zf + 0.08],
            [x + 0.025, y0, zf + 0.08],
            [x + 0.025, y0 + h, zf + 0.08],
            [x - 0.025, y0 + h, zf + 0.08],
            frame,
        );
    }
    for j in 1..ny {
        let y = y0 + j as f64 * h / ny as f64;
        g.quad(
            [cx - w / 2.0, y - 0.025, zf + 0.08],
            [cx + w / 2.0, y - 0.025, zf + 0.08],
            [cx + w / 2.0, y + 0.025, zf + 0.08],
            [cx - w / 2.0, y + 0.025, zf + 0.08],
            frame,
        );
    }
    g.box_(cx, y0 - 0.16, zf + 0.08, w + 0.3, 0.08, 0.16, T.step, 1, None);
}

/// `cabin(...)`: a car's glasshouse.
fn cabin(
    g: &mut Geo,
    zr: f64,
    zf: f64,
    y0: f64,
    y1: f64,
    rr: f64,
    rf: f64,
    hw0: f64,
    hw1: f64,
    glass: Col,
    roof: Col,
    bpil: Option<f64>,
) {
    let (blr, brr, blf, brf) = ([-hw0, y0, zr], [hw0, y0, zr], [-hw0, y0, zf], [hw0, y0, zf]);
    let (tlr, trr, tlf, trf) = ([-hw1, y1, zr + rr], [hw1, y1, zr + rr], [-hw1, y1, zf - rf], [hw1, y1, zf - rf]);
    g.quad(blf, brf, trf, tlf, glass);
    g.quad(brr, blr, tlr, trr, glass);
    g.quad(brf, brr, trr, trf, glass);
    g.quad(blr, blf, tlf, tlr, glass);
    g.quad(tlf, trf, trr, tlr, roof);
    if let Some(bp) = bpil {
        for s in [1.0, -1.0] {
            let zb = bp;
            let zt = bp + (rr - rf) * 0.5;
            let (x0, x1) = (s * (hw0 + 0.01), s * (hw1 + 0.01));
            let p = [[x0, y0, zb - 0.07], [x0, y0, zb + 0.07], [x1, y1, zt + 0.07], [x1, y1, zt - 0.07]];
            if s > 0.0 {
                g.quad(p[1], p[0], p[3], p[2], roof);
            } else {
                g.quad(p[0], p[1], p[2], p[3], roof);
            }
        }
    }
}

fn wheel(g: &mut Geo, x: f64, z: f64, r: f64, w: f64) {
    g.push(x, r, z, 0.0, 0.0, PI / 2.0, 1.0);
    g.cyl(0.0, -w / 2.0, 0.0, r, w, 7, T.black, 3, r, Some(T.metal));
    g.pop();
}

/// `CAR_DIMS`: [L, W, H] by kind.
pub fn car_dims(kind: &str) -> [f64; 3] {
    match kind {
        "hatch" => [3.9, 1.62, 1.38],
        "estate" => [4.4, 1.7, 1.42],
        "mini" => [3.05, 1.41, 1.35],
        "van" => [4.5, 1.9, 2.05],
        _ => [4.3, 1.7, 1.38],
    }
}

/// `car2(g, r, paint, kind = 'saloon')`: a parked 1980 car, front along +z.
pub fn car2(g: &mut Geo, r: &mut Rng, paint: u32, kind: &str) {
    let p = c(paint);
    let [l, w, h] = car_dims(kind);
    let hw = w / 2.0;
    let wr = if kind == "mini" {
        0.26
    } else if kind == "van" {
        0.35
    } else {
        0.31
    };
    let wb = if kind == "mini" { l * 0.66 } else { l * 0.6 };
    let under = shade(p, 0.55);
    g.box_(0.0, 0.16, 0.0, w - 0.1, 0.12, l - 0.3, T.dark, 1, None);
    if kind == "van" {
        let zc = l / 2.0 - 1.75;
        g.box_(0.0, 0.28, (-l / 2.0 + zc) / 2.0, w, h - 0.3, zc + l / 2.0, p, 1, None);
        g.box_(0.0, 0.28, zc + 0.475, w - 0.04, 0.62, 0.95, p, 1, None);
        g.box_(0.0, 0.28, l / 2.0 - 0.4, w - 0.06, 0.55, 0.8, p, 1, None);
        cabin(g, zc, l / 2.0 - 0.8, 0.9, h - 0.05, 0.0, 0.42, hw - 0.02, hw - 0.06, T.glass2, p, None);
        g.quad(
            [-hw - 0.01, 0.3, -l / 2.0 + 0.6],
            [-hw - 0.01, 0.3, l / 2.0 - 1.9],
            [-hw - 0.01, 0.34, l / 2.0 - 1.9],
            [-hw - 0.01, 0.34, -l / 2.0 + 0.6],
            T.dark,
        );
        g.box_(0.0, h - 0.02, -0.6, w - 0.3, 0.06, l - 1.8, shade(p, 0.9), 0, None);
    } else {
        let waist = if kind == "mini" { 0.82 } else { 0.86 };
        g.box_(0.0, 0.28, 0.0, w, waist - 0.28, l, p, 1, None);
        g.box_(0.0, waist - 0.02, l * 0.33, w - 0.12, 0.04, l * 0.3, shade(p, 1.06), 0, None);
        let zr = if kind == "saloon" {
            -l * 0.28
        } else if kind == "estate" {
            -l / 2.0 + 0.12
        } else if kind == "mini" {
            -l / 2.0 + 0.3
        } else {
            -l / 2.0 + 0.22
        };
        let zf = if kind == "mini" { l * 0.16 } else { l * 0.12 };
        let rr = if kind == "saloon" {
            0.45
        } else if kind == "estate" {
            0.06
        } else if kind == "mini" {
            0.12
        } else {
            0.55
        };
        cabin(
            g,
            zr,
            zf,
            waist,
            h,
            rr,
            if kind == "mini" { 0.22 } else { 0.5 },
            hw - 0.03,
            hw - 0.14,
            T.glass2,
            p,
            if kind == "mini" { None } else { Some((zr + zf) / 2.0) },
        );
        if kind == "estate" && r.f() < 0.5 {
            for s in [-1.0, 1.0] {
                g.box_(s * (hw - 0.2), h, -0.2, 0.05, 0.05, l * 0.55, T.metal, 0, None);
            }
        }
    }
    for [x, z] in [[hw - 0.06, wb / 2.0], [-hw + 0.06, wb / 2.0], [hw - 0.06, -wb / 2.0], [-hw + 0.06, -wb / 2.0]] {
        wheel(g, x, z, wr, 0.18);
        g.box_(x, wr + 0.02, z, 0.08, 0.3, wr * 2.3, under, 3, None);
    }
    for s in [1.0, -1.0] {
        g.box_(
            0.0,
            0.3,
            s * (l / 2.0 + 0.04),
            w + 0.02,
            0.13,
            0.1,
            if kind == "van" { T.dark } else { T.metal },
            0,
            None,
        );
    }
    g.quad(
        [-0.45, 0.48, l / 2.0 + 0.005],
        [0.45, 0.48, l / 2.0 + 0.005],
        [0.45, 0.7, l / 2.0 + 0.005],
        [-0.45, 0.7, l / 2.0 + 0.005],
        T.dark,
    );
    for x in [-hw + 0.25, hw - 0.25] {
        g.quad(
            [x - 0.13, 0.52, l / 2.0 + 0.01],
            [x + 0.13, 0.52, l / 2.0 + 0.01],
            [x + 0.13, 0.7, l / 2.0 + 0.01],
            [x - 0.13, 0.7, l / 2.0 + 0.01],
            c(0xf2f0e2),
        );
        g.quad(
            [-x - 0.12, 0.5, -l / 2.0 - 0.01],
            [-x + 0.12, 0.5, -l / 2.0 - 0.01],
            [-x + 0.12, 0.7, -l / 2.0 - 0.01],
            [-x - 0.12, 0.7, -l / 2.0 - 0.01],
            T.red,
        );
    }
    g.quad(
        [-0.26, 0.38, l / 2.0 + 0.1],
        [0.26, 0.38, l / 2.0 + 0.1],
        [0.26, 0.5, l / 2.0 + 0.1],
        [-0.26, 0.5, l / 2.0 + 0.1],
        T.white,
    );
    g.quad(
        [0.26, 0.42, -l / 2.0 - 0.01],
        [-0.26, 0.42, -l / 2.0 - 0.01],
        [-0.26, 0.54, -l / 2.0 - 0.01],
        [0.26, 0.54, -l / 2.0 - 0.01],
        T.yellow,
    );
}

/// `landRover(g, r, paint)`: the farm / coastguard Land Rover.
pub fn land_rover(g: &mut Geo, r: &mut Rng, paint: Option<u32>) {
    let p = c(match paint {
        Some(p) => p,
        None => r.pick(&[0x5a6a4a, 0x2a4a6a, 0xd8d4c4, 0x8a8a7a, 0x3a5a3a]),
    });
    g.box_(0.0, 0.4, 0.0, 1.68, 0.92, 4.4, p, 1, None);
    let top = if r.f() < 0.5 { c(0xe8e6dc) } else { p };
    g.box_(0.0, 1.32, -0.55, 1.64, 0.82, 2.9, top, 1, None);
    g.quad([-0.78, 1.36, 0.92], [0.78, 1.36, 0.92], [0.76, 1.9, 0.9], [-0.76, 1.9, 0.9], T.glass2);
    g.push(0.0, 1.33, 1.5, 0.0, -1.4, 0.0, 1.0);
    g.cyl(0.0, -0.1, 0.0, 0.36, 0.2, 7, T.black, 3, 0.36, Some(T.metal));
    g.pop();
    for [x, z] in [[0.82, 1.4], [-0.82, 1.4], [0.82, -1.35], [-0.82, -1.35]] {
        wheel(g, x, z, 0.4, 0.24);
    }
    g.box_(0.0, 0.36, 2.25, 1.7, 0.14, 0.12, T.black, 0, None);
    g.box_(0.0, 0.36, -2.25, 1.7, 0.14, 0.12, T.black, 0, None);
    g.quad([-0.6, 0.72, 2.205], [0.6, 0.72, 2.205], [0.6, 1.2, 2.205], [-0.6, 1.2, 2.205], T.dark);
}

/// `pubFront(g, r, uw, d, fh)`: the pub's ground floor (drawn by models.js terrace for unit 0 of a pub).
pub fn pub_front(g: &mut Geo, r: &mut Rng, uw: f64, d: f64, fh: f64) {
    let pc = pick_col(r, &[0x1e3a2a, 0x5a1a1a, 0x1a1a1a, 0x22304a, 0x4a2a1a]);
    let zf = d / 2.0;
    g.box_(0.0, 0.0, zf + 0.02, uw, 0.85, 0.12, pc, 1, None);
    let (x0, x1) = (-uw / 2.0 + 0.4, uw / 2.0 - 1.6);
    let n = if (x1 - x0) > 4.4 { 2 } else { 1 };
    let bw = m::min(2.4, (x1 - x0) / n as f64 - 0.4);
    for i in 0..n {
        let cx = x0 + (i as f64 + 0.5) * (x1 - x0) / n as f64;
        g.box_(cx, 0.55, zf + 0.25, bw + 0.3, 0.3, 0.5, pc, 1, None);
        g.box_(cx, 2.35, zf + 0.25, bw + 0.3, 0.12, 0.5, pc, 0, None);
        pane_win(g, cx, 0.85, zf + 0.42, bw, 1.45, 4, 3, Some(T.cream));
    }
    g.box_(0.0, 2.6, zf + 0.06, uw - 0.1, 0.6, 0.18, pc, 1, None);
    let nl = 7.0 + (r.f() * 6.0).floor();
    let lx = -nl * 0.17;
    let mut k = 0.0;
    while k < nl {
        if r.f() > 0.12 {
            g.quad(
                [lx + k * 0.34, 2.72, zf + 0.16],
                [lx + k * 0.34 + 0.22, 2.72, zf + 0.16],
                [lx + k * 0.34 + 0.22, 3.08, zf + 0.16],
                [lx + k * 0.34, 3.08, zf + 0.16],
                T.cream,
            );
        }
        k += 1.0;
    }
    let dx = uw / 2.0 - 0.85;
    g.quad(
        [dx - 0.5, 0.0, zf + 0.07],
        [dx + 0.5, 0.0, zf + 0.07],
        [dx + 0.5, 2.25, zf + 0.07],
        [dx - 0.5, 2.25, zf + 0.07],
        T.cream,
    );
    g.quad(
        [dx - 0.45, 0.0, zf + 0.09],
        [dx + 0.45, 0.0, zf + 0.09],
        [dx + 0.45, 2.1, zf + 0.09],
        [dx - 0.45, 2.1, zf + 0.09],
        shade(pc, 1.3),
    );
    g.box_(dx, 2.35, zf + 0.35, 0.22, 0.3, 0.22, T.black, 0, None);
    g.box_(dx, 2.38, zf + 0.35, 0.16, 0.22, 0.24, c(0xf0e0a0), 0, None);
    let sx = -uw / 2.0 + 0.3;
    g.strut([sx, fh + 0.9, zf], [sx, fh + 0.9, zf + 1.3], 0.05, T.black);
    g.strut([sx, fh + 0.4, zf], [sx, fh + 0.9, zf + 0.9], 0.03, T.black);
    g.box_(sx, fh - 0.35, zf + 0.85, 0.08, 1.15, 0.9, pc, 0, None);
    let p0 = pick_col(r, &[0xb8302a, 0x2a5a9a, 0xd8b030, 0x3a7a3a, 0xe8e0d0]);
    let p1 = pick_col(r, &[0xe8e0d0, 0x1a1a1a, 0xa86a2a, 0x5a8ac8]);
    for s in [1.0, -1.0] {
        g.push(sx + s * 0.045, fh - 0.25, zf + 0.85, s * PI / 2.0, 0.0, 0.0, 1.0);
        g.quad([-0.35, 0.0, 0.0], [0.35, 0.0, 0.0], [0.35, 0.85, 0.0], [-0.35, 0.85, 0.0], p0);
        g.quad([-0.2, 0.15, 0.005], [0.2, 0.15, 0.005], [0.12, 0.6, 0.005], [-0.12, 0.6, 0.005], p1);
        g.pop();
    }
    for x in [x0 - 0.1, dx - 0.75] {
        g.strut([x, 2.5, zf + 0.05], [x, 2.5, zf + 0.4], 0.03, T.black);
        let bc = pick_col(r, &[0xc83a5a, 0xd8a83a, 0xe85a3a]);
        g.blob(x, 2.15, zf + 0.42, 0.28, 0.22, 0.28, bc, Some(c(0x3a7a2a)));
    }
}

/// `picnic(g, r)`: a pub's picnic table.
pub fn picnic(g: &mut Geo, _r: &mut Rng) {
    let w = T.wood2;
    g.box_(0.0, 0.72, 0.0, 1.8, 0.05, 0.75, w, 0, None);
    for s in [-1.0, 1.0] {
        g.box_(0.0, 0.42, s * 0.62, 1.8, 0.04, 0.28, w, 0, None);
    }
    for x in [-0.7, 0.7] {
        for s in [-1.0, 1.0] {
            g.strut([x, 0.0, s * 0.75], [x, 0.72, 0.0], 0.06, shade(w, 0.8));
        }
    }
}

/// `school(g, r, o)`: the Victorian board school with its playground and railings.
pub fn school(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d, drop) = (o.num("w"), o.num("d"), o.num("drop"));
    let bd = 8.0;
    let bz = -d / 2.0 + bd / 2.0;
    let hh = 4.2;
    let stone = pick_col(r, &[0x8f897c, 0x9a9384, 0xa0624a, 0x86463a]);
    let roof = pick_col(r, &[0x3d424a, 0x4b515b]);
    g.box_(0.0, -drop, 0.0, w + 0.24, drop + 0.12, d + 0.24, c(0x8a857a), 1, None);
    g.box_(0.0, 0.12, bz + bd / 2.0 + (d - bd) / 2.0, w - 0.6, 0.04, d - bd - 0.6, T.tarmac, 1, None);
    let pz = bz + bd / 2.0 + (d - bd) / 2.0;
    let ln = T.white;
    for k in 0..8 {
        let x = -w / 2.0 + 2.2 + (k % 2) as f64 * 0.6 * if k > 2 && k < 6 { 1.0 } else { 0.0 };
        let z = pz - 2.0 + (k as f64).floor() * 0.6;
        g.quad([x, 0.17, z], [x + 0.5, 0.17, z], [x + 0.5, 0.17, z - 0.5], [x, 0.17, z - 0.5], ln);
    }
    g.cyl(w / 2.0 - 3.0, 0.12, pz, 0.05, 3.05, 5, T.metal, 0, 0.05, None);
    g.cyl(w / 2.0 - 3.0, 3.05, pz + 0.25, 0.25, 0.04, 8, c(0xc04020), 0, 0.25, None);
    g.push(0.0, 0.0, bz, 0.0, 0.0, 0.0, 1.0);
    g.box_(0.0, 0.0, 0.0, w, hh, bd, stone, 1, None);
    g.gable(0.0, hh, 0.0, w, bd, bd * 0.62, roof, Some(stone), 0.4);
    let nw = ((w - 6.0) / 2.6).floor();
    let mut i = 0.0;
    while i < nw {
        let cx = -w / 2.0 + 3.0 + (i + 0.5) * (w - 6.0) / nw;
        pane_win(g, cx, 1.0, bd / 2.0, 1.4, 2.4, 3, 4, None);
        i += 1.0;
    }
    for s in [-1.0, 1.0] {
        g.push(s * (w / 2.0 - 1.6), 0.0, bd / 2.0 + 1.1, 0.0, 0.0, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, 2.4, 2.9, 2.2, stone, 1, None);
        g.gable(0.0, 2.9, 0.0, 2.4, 2.2, 1.1, roof, Some(stone), 0.12);
        g.pop();
        g.push(s * (w / 2.0 - 1.6), 0.0, bd / 2.0 + 2.2, 0.0, 0.0, 0.0, 1.0);
        let dc = pick_col(r, &[0x2a4a7a, 0x2f5a3a, 0x5a3a22]);
        g.quad([-0.5, 0.0, 0.02], [0.5, 0.0, 0.02], [0.5, 2.1, 0.02], [-0.5, 2.1, 0.02], dc);
        g.quad([-0.45, 2.35, 0.02], [0.45, 2.35, 0.02], [0.45, 2.65, 0.02], [-0.45, 2.65, 0.02], T.cream);
        g.pop();
    }
    g.push(w / 2.0 + 0.05, hh + bd * 0.62 - 0.3, 0.0, 0.0, 0.0, 0.0, 1.0);
    g.box_(0.0, 0.0, 0.0, 0.9, 1.1, 0.9, stone, 1, None);
    g.pyramid(0.0, 1.1, 0.0, 1.2, 1.2, 0.8, roof);
    g.cyl(0.0, 0.35, 0.0, 0.18, 0.4, 6, c(0x8a6a2a), 2, 0.08, None);
    g.pop();
    for s in [-1.0, 1.0] {
        g.box_(s * (w / 2.0 - 4.5), hh + bd * 0.3, 0.0, 0.8, 1.9, 0.6, stone, 1, None);
    }
    g.pop();
    let rz = d / 2.0 - 0.15;
    for s in [-1.0, 1.0] {
        let (xa, xb) = (s * 1.4, s * (w / 2.0 - 0.2));
        g.strut([xa, 1.05, rz], [xb, 1.05, rz], 0.04, T.black);
        g.strut([xa, 0.25, rz], [xb, 0.25, rz], 0.04, T.black);
        let mut x = m::min(xa, xb);
        while x <= m::max(xa, xb) + 1e-3 {
            g.box_(x, 0.1, rz, 0.035, 1.15, 0.035, T.black, 3, None);
            x += 0.5;
        }
    }
    for s in [-1.0, 1.0] {
        g.box_(s * (w / 2.0 - 0.15), 0.1, 0.0, 0.08, 1.0, d - 0.4, stone, 1, None);
    }
}

/// `postSign(g, r, kind)`: 'school' | 'limit' | 'name' | 'finger' | 'bus'.
pub fn post_sign(g: &mut Geo, r: &mut Rng, kind: &str) {
    let post = if kind == "finger" { T.white } else { T.metal };
    g.cyl(
        0.0,
        0.0,
        0.0,
        if kind == "finger" { 0.07 } else { 0.045 },
        if kind == "finger" { 2.6 } else { 2.4 },
        5,
        post,
        0,
        if kind == "finger" { 0.07 } else { 0.045 },
        None,
    );
    if kind == "school" || kind == "limit" {
        g.push(0.0, 2.0, 0.05, 0.0, 0.0, 0.0, 1.0);
        if kind == "school" {
            g.tri([-0.4, -0.3, 0.0], [0.4, -0.3, 0.0], [0.0, 0.42, 0.0], T.red);
            g.tri([-0.29, -0.24, 0.01], [0.29, -0.24, 0.01], [0.0, 0.27, 0.01], T.white);
            g.quad([-0.1, -0.2, 0.02], [0.04, -0.2, 0.02], [0.04, 0.08, 0.02], [-0.1, 0.08, 0.02], T.black);
            g.box_(0.0, -0.55, 0.0, 0.6, 0.18, 0.02, T.white, 0, None);
        } else {
            g.push(0.0, 0.0, 0.0, 0.0, PI / 2.0, 0.0, 1.0);
            g.cyl(0.0, 0.0, 0.0, 0.32, 0.03, 12, T.red, 2, 0.32, None);
            g.cyl(0.0, 0.03, 0.0, 0.24, 0.01, 12, T.white, 2, 0.24, None);
            g.pop();
            g.quad([-0.1, -0.08, 0.05], [-0.02, -0.08, 0.05], [-0.02, 0.1, 0.05], [-0.1, 0.1, 0.05], T.black);
            g.quad([0.02, -0.08, 0.05], [0.1, -0.08, 0.05], [0.1, 0.1, 0.05], [0.02, 0.1, 0.05], T.black);
        }
        g.pop();
    } else if kind == "name" {
        g.cyl(1.4, 0.0, 0.0, 0.045, 1.6, 5, T.metal, 0, 0.045, None);
        g.box_(0.7, 1.0, 0.0, 1.6, 0.6, 0.05, T.white, 0, None);
        g.box_(0.7, 1.05, 0.03, 1.2, 0.2, 0.01, T.black, 0, None);
    } else if kind == "finger" {
        let a0 = 0.4 + r.f() * 0.6;
        let a1 = -0.8 - r.f() * 0.8;
        for (y, a) in [(2.3, a0), (2.05, a1)] {
            g.push(0.0, y, 0.0, a, 0.0, 0.0, 1.0);
            g.box_(0.55, 0.0, 0.0, 1.0, 0.18, 0.04, T.white, 0, None);
            g.box_(0.5, 0.05, 0.025, 0.7, 0.07, 0.01, T.black, 0, None);
            g.pop();
        }
        g.box_(0.0, 2.6, 0.0, 0.18, 0.12, 0.18, T.red, 0, None);
    } else if kind == "bus" {
        g.box_(0.22, 2.0, 0.0, 0.42, 0.42, 0.04, c(0xd8b030), 0, None);
        g.box_(0.22, 2.0, 0.025, 0.3, 0.1, 0.01, c(0x1e4a8a), 0, None);
        g.box_(0.0, 1.4, 0.06, 0.3, 0.4, 0.04, T.white, 0, None);
    }
}

/// `phoneK6(g)`: the K6 kiosk.
pub fn phone_k6(g: &mut Geo) {
    g.box_(0.0, 0.0, 0.0, 0.92, 0.25, 0.92, T.red, 1, None);
    g.box_(0.0, 0.25, 0.0, 0.9, 2.2, 0.9, T.red, 1, None);
    g.box_(0.0, 2.45, 0.0, 0.98, 0.18, 0.98, T.red, 1, None);
    g.box_(0.0, 2.63, 0.0, 0.84, 0.12, 0.84, T.red, 0, None);
    g.pyramid(0.0, 2.75, 0.0, 0.84, 0.84, 0.14, T.red);
    for i in 0..4 {
        g.push(0.0, 0.0, 0.0, i as f64 * PI / 2.0, 0.0, 0.0, 1.0);
        g.quad([-0.33, 0.45, 0.455], [0.33, 0.45, 0.455], [0.33, 2.25, 0.455], [-0.33, 2.25, 0.455], T.glass2);
        for j in 1..8 {
            let y = 0.45 + j as f64 * 1.8 / 8.0;
            g.quad(
                [-0.33, y - 0.02, 0.465],
                [0.33, y - 0.02, 0.465],
                [0.33, y + 0.02, 0.465],
                [-0.33, y + 0.02, 0.465],
                T.red,
            );
        }
        for x in [-0.11, 0.11] {
            g.quad(
                [x - 0.02, 0.45, 0.465],
                [x + 0.02, 0.45, 0.465],
                [x + 0.02, 2.25, 0.465],
                [x - 0.02, 2.25, 0.465],
                T.red,
            );
        }
        g.quad([-0.3, 2.47, 0.5], [0.3, 2.47, 0.5], [0.3, 2.6, 0.5], [-0.3, 2.6, 0.5], c(0xf0f0e8));
        g.pop();
    }
}

/// `pillarBox(g)`.
pub fn pillar_box(g: &mut Geo) {
    g.cyl(0.0, 0.0, 0.0, 0.3, 0.12, 9, T.black, 0, 0.3, None);
    g.cyl(0.0, 0.12, 0.0, 0.27, 1.25, 9, T.red, 0, 0.27, None);
    g.cyl(0.0, 1.37, 0.0, 0.32, 0.08, 9, T.red, 2, 0.32, None);
    g.cyl(0.0, 1.45, 0.0, 0.3, 0.1, 9, T.red, 2, 0.1, None);
    g.box_(0.0, 1.12, 0.26, 0.3, 0.05, 0.04, T.black, 0, None);
    g.box_(0.0, 0.75, 0.27, 0.16, 0.2, 0.02, T.white, 0, None);
}

/// `lampColumn(g)`: a 1970s concrete column with a sodium lantern.
pub fn lamp_column(g: &mut Geo) {
    g.cyl(0.0, 0.0, 0.0, 0.11, 6.2, 6, T.conc, 0, 0.08, None);
    g.strut([0.0, 6.1, 0.0], [0.0, 6.6, 0.5], 0.08, T.conc);
    g.strut([0.0, 6.6, 0.5], [0.0, 6.5, 1.3], 0.07, T.conc);
    g.box_(0.0, 6.25, 1.35, 0.32, 0.22, 0.75, T.conc2, 0, None);
    g.box_(0.0, 6.2, 1.35, 0.24, 0.06, 0.6, c(0xe8b860), 0, None);
}

/// `litterBin(g)`.
pub fn litter_bin(g: &mut Geo) {
    g.cyl(0.0, 0.0, 0.0, 0.05, 0.6, 4, T.black, 0, 0.05, None);
    g.cyl(0.0, 0.45, 0.0, 0.24, 0.6, 7, c(0x2a4a2a), 2, 0.26, Some(T.black));
}

/// `chapel(g, r, o)`: a nonconformist chapel, gable end to the street.
pub fn chapel(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d, drop) = (o.num("w"), o.num("d"), o.num("drop"));
    let hh = 6.2;
    let wall = pick_col(r, &[0xd8d2c4, 0xc9c0a8, 0x9a9384, 0xe6dccc]);
    let roof = pick_col(r, &[0x3d424a, 0x4b515b]);
    g.box_(0.0, -drop, 0.0, w + 0.24, drop + 0.25, d + 0.24, c(0x8a857a), 1, None);
    g.box_(0.0, 0.0, -1.0, w, hh, d - 2.0, wall, 1, None);
    g.push(0.0, 0.0, -1.0, PI / 2.0, 0.0, 0.0, 1.0);
    g.gable(0.0, hh, 0.0, d - 2.0, w, w * 0.42, roof, Some(wall), 0.3);
    g.pop();
    let zf = d / 2.0 - 1.0;
    for s in [-1.0, 1.0] {
        pane_win(g, s * w * 0.27, 1.6, zf, 1.1, 3.0, 2, 5, None);
        g.tri(
            [s * w * 0.27 - 0.65, 4.7, zf + 0.04],
            [s * w * 0.27 + 0.65, 4.7, zf + 0.04],
            [s * w * 0.27, 5.3, zf + 0.04],
            T.frame,
        );
    }
    g.quad([-0.7, 0.0, zf + 0.05], [0.7, 0.0, zf + 0.05], [0.7, 2.6, zf + 0.05], [-0.7, 2.6, zf + 0.05], c(0x3a2a1a));
    g.box_(0.0, 2.65, zf + 0.12, 2.0, 0.15, 0.25, shade(wall, 0.85), 0, None);
    g.tri([-1.0, 2.8, zf + 0.15], [1.0, 2.8, zf + 0.15], [0.0, 3.5, zf + 0.15], shade(wall, 0.85));
    g.quad(
        [-0.7, 5.6, zf + 0.04],
        [0.7, 5.6, zf + 0.04],
        [0.7, 6.2, zf + 0.04],
        [-0.7, 6.2, zf + 0.04],
        shade(wall, 0.82),
    );
    for i in 0..3 {
        for s in [-1.0, 1.0] {
            g.push(
                s * w / 2.0,
                0.0,
                -1.0 - (d - 2.0) / 2.0 + 1.6 + i as f64 * (d - 5.2) / 2.0,
                s * PI / 2.0,
                0.0,
                0.0,
                1.0,
            );
            pane_win(g, 0.0, 1.6, 0.0, 1.0, 2.6, 2, 4, None);
            g.pop();
        }
    }
    for s in [-1.0, 1.0] {
        let (xa, xb) = (s * 1.0, s * w / 2.0);
        g.strut([xa, 0.9, d / 2.0], [xb, 0.9, d / 2.0], 0.04, T.black);
        let mut x = m::min(xa, xb);
        while x <= m::max(xa, xb) {
            g.box_(x, -0.2, d / 2.0, 0.03, 1.15, 0.03, T.black, 3, None);
            x += 0.4;
        }
        g.strut([xb, 0.9, d / 2.0], [xb, 0.9, zf], 0.04, T.black);
    }
}

/// `slipway(g, r, len, depth)`: a concrete slip into the water along +z.
pub fn slipway(g: &mut Geo, _r: &mut Rng, len: f64, depth: f64) {
    let n = m::max(2.0, m::round(len / 3.0));
    let mut i = 0.0;
    while i < n {
        let (t0, t1) = (i / n, (i + 1.0) / n);
        let (y0, y1, z0, z1) = (-depth * t0, -depth * t1, t0 * len, t1 * len);
        let cc = if t0 > 0.45 { c(0x4a5a3a) } else { T.conc };
        g.quad([-2.0, y0, z0], [-2.0, y1, z1], [2.0, y1, z1], [2.0, y0, z0], cc);
        for s in [-1.0, 1.0] {
            let x = s * 2.0;
            let (a, b, a2, b2) = ([x, y0, z0], [x, y1, z1], [x, y0 - 3.0, z0], [x, y1 - 3.0, z1]);
            if s > 0.0 {
                g.quad(a2, b2, b, a, T.conc2);
            } else {
                g.quad(b2, a2, a, b, T.conc2);
            }
        }
        i += 1.0;
    }
}

pub fn hand_crane(g: &mut Geo) {
    g.cyl(0.0, 0.0, 0.0, 0.22, 3.6, 6, c(0x2a4a3a), 2, 0.22, None);
    g.strut([0.0, 1.0, 0.0], [0.0, 4.6, 2.6], 0.14, c(0x2a4a3a));
    g.strut([0.0, 3.6, 0.0], [0.0, 4.6, 2.6], 0.06, T.black);
    g.box_(0.0, 1.1, -0.35, 0.5, 0.5, 0.4, c(0x2a4a3a), 1, None);
    g.strut([0.0, 4.6, 2.6], [0.0, 3.0, 2.6], 0.03, T.black);
    g.box_(0.0, 2.9, 2.6, 0.12, 0.2, 0.12, T.black, 0, None);
}
pub fn fish_boxes(g: &mut Geo, r: &mut Rng, n: usize) {
    for i in 0..n {
        let cc = pick_col(r, &[0x2a5a9a, 0xd86a2a, 0xe8e6dc, 0x3a7a5a]);
        g.box_((i % 3) as f64 * 0.85, (i / 6) as f64 * 0.32, ((i / 3) % 2) as f64 * 0.58, 0.8, 0.3, 0.55, cc, 1, None);
    }
}
pub fn net_heap(g: &mut Geo, r: &mut Rng) {
    let cc = pick_col(r, &[0x3a6a4a, 0xc8642a, 0x2a4a6a]);
    g.blob(0.0, 0.3, 0.0, 1.3, 0.45, 0.9, cc, Some(shade(cc, 0.8)));
    for i in 0..5 {
        let z = (r.f() - 0.5) * 0.8;
        g.blob(-1.0 + i as f64 * 0.5, 0.7, z, 0.12, 0.12, 0.12, c(0xe8641e), None);
    }
}
pub fn harbour_office(g: &mut Geo, r: &mut Rng, o: &Item) {
    let cc = pick_col(r, &[0x2a4a6a, 0xe8e4d8, 0x3a5a3a, 0x7a2a22]);
    let drop = o.num("drop");
    g.box_(0.0, -drop, 0.0, 3.6, drop + 2.6, 3.0, cc, 1, None);
    g.gable(0.0, 2.6, 0.0, 3.6, 3.0, 0.9, c(0x3d424a), Some(cc), 0.2);
    pane_win(g, 0.0, 1.0, 1.5, 2.2, 1.0, 3, 2, None);
    g.box_(0.0, 2.0, -1.53, 2.6, 0.4, 0.04, T.white, 0, None);
    g.box_(0.0, 2.06, -1.56, 1.9, 0.14, 0.01, T.black, 0, None);
    g.push(0.0, 0.0, 0.0, PI / 2.0, 0.0, 0.0, 1.0);
    g.quad([-0.45, 0.0, 1.81], [0.45, 0.0, 1.81], [0.45, 2.0, 1.81], [-0.45, 2.0, 1.81], shade(cc, 0.6));
    g.pop();
    g.cyl(-1.4, 2.6, -1.0, 0.03, 2.4, 4, T.metal, 0, 0.03, None);
}
pub fn fuel_tank(g: &mut Geo) {
    for x in [-0.8, 0.8] {
        g.box_(x, 0.0, 0.0, 0.12, 1.0, 1.0, T.metal, 1, None);
    }
    g.cyl_x(0.0, 1.6, 0.0, 0.65, 2.6, 9, c(0x5a6a5a), Some(c(0x4a5a4a)));
    g.cyl(1.0, 0.0, 0.8, 0.12, 1.2, 5, T.red, 2, 0.12, None);
}

/// `boat(g, r, L = 4.6, B = 1.6, D = 0.7, paint)`: an open clinker boat.
pub fn boat(g: &mut Geo, r: &mut Rng, l: f64, b: f64, dd: f64, paint: Option<u32>) {
    let cc = c(match paint {
        Some(p) => p,
        None => r.pick(&[0x2a5a8a, 0xe8e6dc, 0x3a6a3a, 0xb0402a, 0xd8b030]),
    });
    let inn = c(0x8a6a48);
    let keel = shade(cc, 0.6);
    let n = 7;
    struct St {
        z: f64,
        b: f64,
        y: f64,
    }
    let mut st: Vec<St> = Vec::new();
    for i in 0..=n {
        let t = i as f64 / n as f64;
        let z = -l / 2.0 + t * l;
        let bb = b / 2.0
            * m::min(1.0, 1.35 * m::pow(m::sin(std::f64::consts::PI * (0.18 + 0.82 * t)), 0.7))
            * if t > 0.92 { (1.0 - t) / 0.08 } else { 1.0 };
        let sheer = dd + 0.2 * m::pow(t - 0.5, 2.0) * 4.0 * if t > 0.5 { 1.3 } else { 0.6 };
        st.push(St { z, b: m::max(0.02, bb), y: sheer });
    }
    st[0].b = b / 2.0 * 0.62;
    for i in 0..n {
        let (a, bq) = (&st[i], &st[i + 1]);
        for s in [1.0, -1.0] {
            let (k0, k1) = ([0.0, 0.0, a.z], [0.0, 0.0, bq.z]);
            let (c0, c1) = ([s * a.b * 0.85, a.y * 0.4, a.z], [s * bq.b * 0.85, bq.y * 0.4, bq.z]);
            let (g0, g1) = ([s * a.b, a.y, a.z], [s * bq.b, bq.y, bq.z]);
            if s > 0.0 {
                g.quad(k1, k0, c0, c1, keel);
                g.quad(c1, c0, g0, g1, cc);
                g.quad(k0, k1, c1, c0, inn);
                g.quad(c0, c1, g1, g0, inn);
            } else {
                g.quad(k0, k1, c1, c0, keel);
                g.quad(c0, c1, g1, g0, cc);
                g.quad(k1, k0, c0, c1, inn);
                g.quad(c1, c0, g0, g1, inn);
            }
        }
    }
    let t = &st[0];
    g.quad([t.b, t.y, t.z], [-t.b, t.y, t.z], [-t.b * 0.85, t.y * 0.4, t.z], [t.b * 0.85, t.y * 0.4, t.z], cc);
    g.quad([-t.b, t.y, t.z], [t.b, t.y, t.z], [t.b * 0.85, t.y * 0.4, t.z], [-t.b * 0.85, t.y * 0.4, t.z], inn);
    for tt in [0.3, 0.6] {
        let z = -l / 2.0 + tt * l;
        g.box_(0.0, dd * 0.62, z, b * 0.82, 0.05, 0.22, T.wood2, 0, None);
    }
}
pub fn buoy(g: &mut Geo, r: &mut Rng) {
    let cc = pick_col(r, &[0xe8641e, 0xd8d8d0, 0xc82a1e]);
    g.cyl(0.0, -0.3, 0.0, 0.35, 0.7, 7, cc, 2, 0.35, None);
    g.cyl(0.0, 0.4, 0.0, 0.04, 0.4, 4, T.metal, 0, 0.04, None);
}

// ------------------------------------------------------------------------------------------- the farmyard

/// `parlour(g, r, o)`: a 1960s milking parlour with its feed hopper.
pub fn parlour(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d, drop) = (o.num("w"), o.num("d"), o.num("drop"));
    let wall = pick_col(r, &[0xb8b4a8, 0xc8c4b8, 0x9a958a]);
    let roof = pick_col(r, &[0x9a9a92, 0x8a8a84]);
    g.box_(0.0, -drop, 0.0, w + 0.2, drop + 0.2, d + 0.2, c(0x8a857a), 1, None);
    g.box_(0.0, 0.0, 0.0, w, 3.0, d, wall, 1, None);
    g.gable(0.0, 3.0, 0.0, w, d, 1.1, roof, Some(wall), 0.3);
    let nw = (w / 3.0).floor();
    let mut i = 0.0;
    while i < nw {
        g.quad(
            [-w / 2.0 + 1.0 + i * 3.0, 1.6, d / 2.0 + 0.03],
            [-w / 2.0 + 2.2 + i * 3.0, 1.6, d / 2.0 + 0.03],
            [-w / 2.0 + 2.2 + i * 3.0, 2.3, d / 2.0 + 0.03],
            [-w / 2.0 + 1.0 + i * 3.0, 2.3, d / 2.0 + 0.03],
            T.glass2,
        );
        i += 1.0;
    }
    g.quad(
        [w / 2.0 - 2.5, 0.0, d / 2.0 + 0.03],
        [w / 2.0 - 0.8, 0.0, d / 2.0 + 0.03],
        [w / 2.0 - 0.8, 2.2, d / 2.0 + 0.03],
        [w / 2.0 - 2.5, 2.2, d / 2.0 + 0.03],
        c(0x5a6a5a),
    );
    g.push(-w / 2.0 - 1.6, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    for [x, z] in [[-0.8, -0.8], [0.8, -0.8], [0.8, 0.8], [-0.8, 0.8]] {
        g.strut([x, 0.0, z], [x * 0.7, 2.2, z * 0.7], 0.1, T.metal);
    }
    g.cyl(0.0, 2.0, 0.0, 0.3, 1.4, 8, c(0x8a9aa0), 0, 1.1, None);
    g.cyl(0.0, 3.4, 0.0, 1.1, 3.0, 8, c(0x8a9aa0), 2, 1.1, None);
    g.pop();
}
pub fn bale_stack(g: &mut Geo, _r: &mut Rng) {
    let (cc, c2) = (c(0xc8b060), c(0xb8a050));
    for k in 0..4usize {
        for i in 0..4 - (k >> 1) {
            for j in 0..2usize {
                g.box_(
                    i as f64 * 1.0 + (k % 2) as f64 * 0.2,
                    k as f64 * 0.42,
                    j as f64 * 0.5,
                    0.95,
                    0.4,
                    0.47,
                    if (i + j + k) % 2 == 1 { cc } else { c2 },
                    1,
                    None,
                );
            }
        }
    }
}
pub fn muck_heap(g: &mut Geo) {
    g.blob(0.0, 0.2, 0.0, 2.6, 0.9, 1.8, c(0x4a3a26), Some(c(0x5a4630)));
}
pub fn trough(g: &mut Geo) {
    g.box_(0.0, 0.0, 0.0, 2.4, 0.65, 0.7, T.conc2, 1, None);
    g.box_(0.0, 0.6, 0.0, 2.2, 0.03, 0.5, c(0x5a6a74), 0, None);
}
pub fn trailer(g: &mut Geo, r: &mut Rng) {
    let cc = pick_col(r, &[0xb02a1e, 0x2a4a8a, 0x5a6a4a]);
    g.box_(0.0, 0.75, 0.0, 2.2, 0.15, 4.2, T.metal, 1, None);
    for s in [-1.0, 1.0] {
        g.box_(s * 1.1, 0.9, 0.0, 0.06, 0.6, 4.2, cc, 0, None);
    }
    for s in [-1.0, 1.0] {
        g.box_(0.0, 0.9, s * 2.1, 2.2, 0.6, 0.06, cc, 0, None);
    }
    g.strut([0.0, 0.7, 2.1], [0.0, 0.5, 3.4], 0.1, T.metal);
    for s in [-1.0, 1.0] {
        wheel(g, s * 1.2, -0.2, 0.45, 0.3);
    }
    if r.f() < 0.6 {
        for i in 0..6usize {
            g.box_(
                -0.5 + (i % 2) as f64,
                1.05 + (i / 4) as f64 * 0.4,
                -1.2 + ((i / 2) % 2) as f64 * 1.0,
                0.95,
                0.4,
                0.47 * 2.0,
                c(0xc8b060),
                1,
                None,
            );
        }
    }
}
pub fn churn_stand(g: &mut Geo, _r: &mut Rng) {
    g.box_(0.0, 0.0, 0.0, 1.6, 1.0, 1.0, T.conc, 1, None);
    g.box_(0.0, 1.0, 0.0, 1.7, 0.06, 1.1, T.conc2, 0, None);
    for i in 0..3 {
        let x = -0.5 + i as f64 * 0.5;
        g.cyl(x, 1.06, 0.0, 0.17, 0.55, 7, c(0xb8bcc0), 0, 0.17, None);
        g.cyl(x, 1.61, 0.0, 0.17, 0.12, 7, c(0xa8acb0), 0, 0.1, None);
        g.cyl(x, 1.73, 0.0, 0.11, 0.08, 7, c(0xb8bcc0), 2, 0.11, None);
    }
}

// ------------------------------------------------------------------------------------------- damage and ruins

/// `damageOverlay(g, r, it)`: soot, a burnt hole in the roof, glass and slates in the street.
pub fn damage_overlay(g: &mut Geo, r: &mut Rng, it: &Item) {
    let dm = bld_dims(it);
    let (w, d, hh, dz) = (dm.w, dm.d, dm.h, dm.dz);
    g.push(0.0, 0.0, dz, 0.0, 0.0, 0.0, 1.0);
    for k in 0..3 {
        let s = if k % 2 == 1 { -1.0 } else { 1.0 };
        let x = (r.f() - 0.5) * (w - 2.0);
        let y0 = 0.6 + r.f() * m::max(0.0, hh - 2.5);
        let z = s * (d / 2.0 + 0.05);
        let p = [
            [x - 0.7, y0, z],
            [x + 0.7, y0, z],
            [x + 1.1, m::min(hh + 0.2, y0 + 2.6), z],
            [x - 0.5, m::min(hh + 0.2, y0 + 2.9), z],
        ];
        if s > 0.0 {
            g.quad(p[0], p[1], p[2], p[3], T.soot);
        } else {
            g.quad(p[1], p[0], p[3], p[2], T.soot);
        }
    }
    let hx = (r.f() - 0.5) * (w * 0.5);
    let hw = m::min(2.2, w * 0.25);
    let rh = dm.rh;
    let (t0, t1) = (0.2, 0.75);
    let yy = |t: f64| hh + rh * t;
    let zz = |t: f64| (d / 2.0 + 0.35) * (1.0 - t);
    g.quad(
        [hx - hw, yy(t0) + 0.06, zz(t0)],
        [hx + hw, yy(t0) + 0.06, zz(t0)],
        [hx + hw * 0.8, yy(t1) + 0.06, zz(t1)],
        [hx - hw * 0.8, yy(t1) + 0.06, zz(t1)],
        T.char_,
    );
    for k in -1..=1 {
        let kf = k as f64;
        g.strut([hx + kf * hw * 0.6, yy(t0) + 0.1, zz(t0)], [hx + kf * hw * 0.55, yy(t1) + 0.1, zz(t1)], 0.1, T.char2);
    }
    g.pop();
    for k in 0..7 {
        let x = (r.f() - 0.5) * w;
        let z = dz + d / 2.0 + 0.6 + r.f() * 2.5;
        let bw = 0.3 + r.f() * 0.6;
        let bd = 0.3 + r.f() * 0.5;
        let cc = if r.f() < 0.5 { T.ash } else { c(pal::ROOFS[k % pal::ROOFS.len()]) };
        g.box_(x, -0.05, z, bw, 0.12, bd, cc, 1, None);
    }
}

/// `ruin(g, r, it)`: wall stumps, a heap of rubble, charred beams, the floor black.
pub fn ruin(g: &mut Geo, r: &mut Rng, it: &Item) {
    let dm = bld_dims(it);
    let (w, d, hh, dz) = (dm.w, dm.d, dm.h, dm.dz);
    let wall = match it.get("wall") {
        Some(_) => c(crate::hex(it.num("wall"))),
        None => pick_col(r, &pal::STONE),
    };
    let sw = mixc(wall, T.soot, 0.35);
    g.push(0.0, 0.0, dz, 0.0, 0.0, 0.0, 1.0);
    let drop = crate::or(it.num("drop"), 0.3);
    g.box_(0.0, -drop, 0.0, w + 0.24, drop + 0.27, d + 0.24, c(0x6a665e), 1, None);
    g.quad(
        [-w / 2.0, 0.29, d / 2.0],
        [w / 2.0, 0.29, d / 2.0],
        [w / 2.0, 0.29, -d / 2.0],
        [-w / 2.0, 0.29, -d / 2.0],
        T.char_,
    );
    let sides = [
        [-w / 2.0, d / 2.0, w / 2.0, d / 2.0],
        [w / 2.0, -d / 2.0, -w / 2.0, -d / 2.0],
        [w / 2.0, d / 2.0, w / 2.0, -d / 2.0],
        [-w / 2.0, -d / 2.0, -w / 2.0, d / 2.0],
    ];
    let gable_k: i64 = if r.f() < 0.6 { 2 + (r.f() * 2.0).floor() as i64 } else { -1 };
    for (k, [x0, z0, x1, z1]) in sides.into_iter().enumerate() {
        let l = m::hypot2(x1 - x0, z1 - z0);
        let n = m::max(2.0, m::round(l / 1.6));
        let mut i = 0.0;
        while i < n {
            let t = (i + 0.5) / n;
            let (x, z) = (x0 + (x1 - x0) * t, z0 + (z1 - z0) * t);
            let gab = k as i64 == gable_k;
            let h = if gab {
                hh * (0.7 + 0.3 * m::sin(t * PI)) + dm.rh * 0.6 * m::sin(t * PI) * if r.f() < 0.8 { 1.0 } else { 0.4 }
            } else {
                0.4 + r.f() * hh * (0.25 + 0.5 * m::sin(t * PI))
            };
            let along = (x1 - x0).abs() > (z1 - z0).abs();
            g.box_(
                x,
                0.25,
                z,
                if along { l / n + 0.02 } else { 0.3 },
                h,
                if along { 0.3 } else { l / n + 0.02 },
                if i % 3.0 != 0.0 { wall } else { sw },
                1,
                None,
            );
            i += 1.0;
        }
    }
    for k in 0..4 {
        let x = (r.f() - 0.5) * w * 0.6;
        let z = (r.f() - 0.5) * d * 0.5;
        let rx = 1.2 + r.f() * m::min(2.0, w * 0.2);
        let ry = 0.6 + r.f() * 0.7;
        let rz = 1.0 + r.f() * 1.2;
        g.blob(x, 0.4, z, rx, ry, rz, if k % 2 == 1 { T.ash } else { shade(wall, 0.6) }, Some(T.char2));
    }
    for _ in 0..4 {
        let x = (r.f() - 0.5) * w * 0.7;
        let z = (r.f() - 0.5) * d * 0.6;
        let bx = x + (r.f() - 0.5) * 3.0;
        let by = 1.5 + r.f() * hh * 0.6;
        let bz = z + (r.f() - 0.5) * 3.0;
        g.strut([x, 0.4, z], [bx, by, bz], 0.18, T.char_);
    }
    for k in 0..10 {
        let a = r.f() * 6.283;
        let rr = m::max(w, d) / 2.0 + r.f() * 3.0;
        let bw = 0.3 + r.f() * 0.7;
        let bh = 0.2 + r.f() * 0.3;
        let bd = 0.3 + r.f() * 0.5;
        g.box_(m::cos(a) * rr, -0.1, m::sin(a) * rr * 0.8, bw, bh, bd, if k % 3 != 0 { sw } else { T.ash }, 1, None);
    }
    g.pop();
}
