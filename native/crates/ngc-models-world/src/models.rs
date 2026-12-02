//! `game/js/world/models.js`: the 1980 buildings, harbour and farm kit of the lived-in world as recipes on kit.js's
//! `Geo`. Every recipe builds in a local frame: front (street side) facing +z, floor level at y = 0, `drop` metres of
//! stone plinth below it. The classic recipes (`ARCH.on` false, `?rk=0`) and the near-range architecture (arch.rs)
//! are both ported; the generator `r` is drawn in the JS order on both paths.

use std::f64::consts::PI;
use std::sync::LazyLock;

use ngc_core::jsmath as m;
use ngc_geo::worldkit::{Col, Geo, col, shade};
use ngc_world::layout::Item;
use ngc_world::rooms::{door_u, shop_unit};

use crate::arch::{self, AC, DoorSpec, Gutter, RoofOpts, RowOpts, Style, arch_on, box_a, h01};
use crate::{Rng, hex, seed_of, truthy};

type P3 = [f64; 3];

/// `PAL`.
pub mod pal {
    pub const WALLS: [u32; 9] =
        [0xe9e5da, 0xe8e0c8, 0xe6d6a8, 0xdcc0a8, 0xc9d3d6, 0xb4ada0, 0xd8d2c4, 0xefe9de, 0xd9c79a];
    pub const STONE: [u32; 4] = [0x8f897c, 0x7d786d, 0x9a9384, 0xa59d8a];
    pub const BRICK: [u32; 3] = [0x9a523e, 0x86463a, 0xa0624a];
    pub const ROOFS: [u32; 7] = [0x4b515b, 0x3d424a, 0x575d66, 0xa3553b, 0x8e4a33, 0x6b4330, 0x5c5048];
    pub const DOORS: [u32; 8] = [0x2f5a3a, 0x8a2a22, 0x2a4a7a, 0x222222, 0x5a3a22, 0xc9a227, 0x3f6f7f, 0xe8e8e0];
    pub const SHOPS: [u32; 8] = [0x7a2a2a, 0x2a4a2a, 0x2a3a6a, 0xb08a2a, 0x4a2a5a, 0x2a6a6a, 0xa04020, 0x333333];
    pub const CARS: [u32; 12] = [
        0xb8b4a8, 0x8a2a20, 0x2e4a6e, 0x2f5a3a, 0xd6c27a, 0x6e6a62, 0xe6e2d6, 0x8a6a3a, 0x3a3a3e, 0xa04a1a, 0x5a7a8a,
        0x7a2a4a,
    ];
}

/// `C`: the shared colours (and GLASS2).
pub struct Cc {
    pub glass: Col,
    pub glass2: Col,
    pub frame: Col,
    pub dark: Col,
    pub metal: Col,
    pub wood: Col,
    pub wood2: Col,
    pub step: Col,
    pub red: Col,
    pub white: Col,
    pub black: Col,
    pub rust: Col,
    pub yellow: Col,
}

pub static C: LazyLock<Cc> = LazyLock::new(|| {
    let c = |h: u32| col(h, 1.0);
    Cc {
        glass: c(0x2b3846),
        glass2: c(0x3d4e5c),
        frame: c(0xeceae2),
        dark: c(0x2a2a2a),
        metal: c(0x7c8186),
        wood: c(0x6b5038),
        wood2: c(0x8a6a48),
        step: c(0x9a958a),
        red: c(0xa8281e),
        white: c(0xeeeeea),
        black: c(0x1c1c1e),
        rust: c(0x7a4a32),
        yellow: c(0xd9b23a),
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

const TIN: [u32; 3] = [0x8e9398, 0x8e9398, 0x7d4a36];

/// `roofHex(it)`: with the architecture on, about a third of the houses, cottages and halls get a tin roof.
pub fn roof_hex(it: &Item) -> u32 {
    if !arch_on() || it.t == "terrace" || truthy(it, "farm") {
        return hex(it.num("roof"));
    }
    let k = h01(seed_of(it) as f64, 61.0);
    if k < 0.34 { TIN[((k * 3.0 / 0.34).floor() as usize) % 3] } else { hex(it.num("roof")) }
}

/// windowsZ's / windowsAround's options (`{ spacing, w, h, sill, skip, box, sides }`; 0 = default as `||` reads it).
#[derive(Clone, Copy, Debug, Default)]
struct WinRow {
    spacing: f64,
    w: f64,
    h: f64,
    sill: f64,
    skip: f64,
    box_c: Option<Col>,
    no_sides: bool,
}

fn windows_z(g: &mut Geo, x0: f64, x1: f64, zf: f64, floors: f64, fh: f64, opt: &WinRow) {
    let n = m::max(1.0, ((x1 - x0) / crate::or(opt.spacing, 2.7)).floor());
    let (ww, wh, skip) = (crate::or(opt.w, 1.0), crate::or(opt.h, 1.25), opt.skip);
    let skip_on = skip != 0.0 && !skip.is_nan();
    let mut f = 0.0;
    while f < floors {
        let mut i = 0.0;
        while i < n {
            let cx = x0 + (i + 0.5) * (x1 - x0) / n;
            if skip_on && f == 0.0 && (cx - skip).abs() < 1.3 {
                i += 1.0;
                continue;
            }
            let y0 = f * fh + crate::or(opt.sill, 0.95);
            let (y0, wh) = if f == 0.0 { arch::ground_window(y0, wh) } else { (y0, wh) };
            g.quad(
                [cx - ww / 2.0 - 0.12, y0 - 0.12, zf + 0.04],
                [cx + ww / 2.0 + 0.12, y0 - 0.12, zf + 0.04],
                [cx + ww / 2.0 + 0.12, y0 + wh + 0.1, zf + 0.04],
                [cx - ww / 2.0 - 0.12, y0 + wh + 0.1, zf + 0.04],
                C.frame,
            );
            g.quad(
                [cx - ww / 2.0, y0, zf + 0.08],
                [cx + ww / 2.0, y0, zf + 0.08],
                [cx + ww / 2.0, y0 + wh, zf + 0.08],
                [cx - ww / 2.0, y0 + wh, zf + 0.08],
                if (i + f) % 3.0 != 0.0 { C.glass } else { C.glass2 },
            );
            if let Some(bc) = opt.box_c
                && f == 0.0
                && i % 2.0 == 0.0
            {
                g.box_(cx, y0 - 0.32, zf + 0.22, ww + 0.1, 0.22, 0.3, bc, 1, None);
            }
            i += 1.0;
        }
        f += 1.0;
    }
}

fn windows_around(g: &mut Geo, w: f64, d: f64, floors: f64, fh: f64, opt: &WinRow) {
    windows_z(g, -w / 2.0 + 0.6, w / 2.0 - 0.6, d / 2.0, floors, fh, opt);
    g.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
    windows_z(g, -w / 2.0 + 0.6, w / 2.0 - 0.6, d / 2.0, floors, fh, &WinRow { skip: 0.0, box_c: None, ..*opt });
    g.pop();
    if !opt.no_sides {
        for s in [1.0, -1.0] {
            g.push(0.0, 0.0, 0.0, s * PI / 2.0, 0.0, 0.0, 1.0);
            if d > 5.0 {
                windows_z(
                    g,
                    -d / 2.0 + 1.0,
                    d / 2.0 - 1.0,
                    w / 2.0,
                    floors,
                    fh,
                    &WinRow { skip: 0.0, box_c: None, spacing: 3.4, ..*opt },
                );
            }
            g.pop();
        }
    }
}

fn door(g: &mut Geo, x: f64, zf: f64, color: Col, w: f64, h: f64) {
    g.quad(
        [x - w / 2.0 - 0.12, 0.0, zf + 0.04],
        [x + w / 2.0 + 0.12, 0.0, zf + 0.04],
        [x + w / 2.0 + 0.12, h + 0.12, zf + 0.04],
        [x - w / 2.0 - 0.12, h + 0.12, zf + 0.04],
        C.frame,
    );
    g.quad(
        [x - w / 2.0, 0.0, zf + 0.08],
        [x + w / 2.0, 0.0, zf + 0.08],
        [x + w / 2.0, h, zf + 0.08],
        [x - w / 2.0, h, zf + 0.08],
        color,
    );
    g.box_(x, -0.18, zf + 0.45, w + 0.6, 0.18, 0.8, C.step, 1, None);
}
fn plinth(g: &mut Geo, w: f64, d: f64, drop: f64, c: Col) {
    g.box_(0.0, -drop, 0.0, w + 0.24, drop + 0.25, d + 0.24, c, 1, None);
}
fn chimney(g: &mut Geo, x: f64, y: f64, z: f64, cc: Col, pots: usize) {
    g.box_(x, y, z, 0.8, 1.5, 0.6, cc, 1, None);
    g.box_(x, y + 1.5, z, 0.92, 0.12, 0.72, shade(cc, 0.8), 1, None);
    for i in 0..pots {
        g.cyl(x - 0.18 + i as f64 * 0.36, y + 1.62, z, 0.1, 0.35, 5, C.rust, 0, 0.1, None);
    }
}
fn aerial(g: &mut Geo, x: f64, y: f64, z: f64) {
    g.strut([x, y, z], [x, y + 2.2, z], 0.05, C.metal);
    g.strut([x - 0.5, y + 2.0, z], [x + 0.5, y + 2.0, z], 0.035, C.metal);
    g.strut([x, y + 2.0, z - 0.6], [x, y + 2.0, z + 0.6], 0.035, C.metal);
}

const BOX_COLS: [u32; 4] = [0xb03a2a, 0xd8a83a, 0xc85a8a, 0x3a7a3a];

// ------------------------------------------------------------------------------------------- houses

/// `house(g, r, o)`: detached, 1-2 storeys, gable or hip roof. Returns the chimney tops (local).
pub fn house(g: &mut Geo, r: &mut Rng, o: &Item) -> Vec<P3> {
    let (w, d, fl) = (o.num("w"), o.num("d"), o.num("floors"));
    let fh = 2.8;
    let hh = fl * fh;
    let wall = c(hex(o.num("wall")));
    let roof = c(roof_hex(o));
    let base = match o.get("plinth") {
        Some(_) => c(hex(o.num("plinth"))),
        None => pick_col(r, &pal::STONE),
    };
    plinth(g, w, d, o.num("drop"), base);
    let hip = crate::str_of(o, "roofType") == Some("hip");
    let rh = if hip { d * 0.42 } else { d * if truthy(o, "steep") { 0.62 } else { 0.48 } };
    if arch_on() {
        return house_a(g, r, o, w, d, fl, fh, hh, wall, roof, rh);
    }
    g.box_(0.0, 0.0, 0.0, w, hh, d, wall, 1, None);
    if hip {
        g.hip(0.0, hh, 0.0, w, d, rh, roof, 0.35);
    } else {
        g.gable(0.0, hh, 0.0, w, d, rh, roof, Some(wall), 0.35);
    }
    r.f();
    let dx = door_u(o);
    let (dw, dh) = if arch::scale_refit_on() { (arch::DOOR_OPEN_W, arch::door_head(2.1)) } else { (1.0, 2.1) };
    door(g, dx, d / 2.0, c(hex(o.num("door"))), dw, dh);
    let box_c = if r.f() < 0.4 { Some(pick_col(r, &BOX_COLS)) } else { None };
    windows_around(g, w, d, fl, fh, &WinRow { skip: dx, box_c, ..WinRow::default() });
    if r.f() < 0.35 {
        let py = if arch::scale_refit_on() { dh + 0.15 } else { 2.25 };
        g.box_(dx, py, d / 2.0 + 0.5, 1.8, 0.12, 1.0, roof, 0, None);
        g.strut([dx - 0.8, 0.0, d / 2.0 + 0.95], [dx - 0.8, py, d / 2.0 + 0.95], 0.1, C.frame);
        g.strut([dx + 0.8, 0.0, d / 2.0 + 0.95], [dx + 0.8, py, d / 2.0 + 0.95], 0.1, C.frame);
    }
    let mut tops = Vec::new();
    let nch = if hip {
        1
    } else if r.f() < 0.5 {
        2
    } else {
        1
    };
    for i in 0..nch {
        let cx = if nch == 2 { (if i != 0 { 1.0 } else { -1.0 }) * (w / 2.0 - 0.5) } else { (r.f() - 0.5) * w * 0.5 };
        let cyb = hh + rh * 0.55;
        let cc = if truthy(o, "brickChimney") { pick_col(r, &pal::BRICK) } else { shade(wall, 0.9) };
        chimney(g, cx, cyb, 0.0, cc, 2);
        tops.push([cx, cyb + 1.9, 0.0]);
    }
    if r.f() < 0.7 {
        let x = -w * 0.3 * if r.f() < 0.5 { 1.0 } else { -1.0 };
        aerial(g, x, hh + rh * 0.8, 0.0);
    }
    tops
}

/// sidesA's `opt`: the rowPos options of the front.
fn sides_a(
    g: &mut Geo,
    w: f64,
    d: f64,
    fl: usize,
    fh: f64,
    hh: f64,
    wall: Col,
    st: &Style,
    seed: f64,
    opt: &RowOpts,
    doors: &[DoorSpec],
    sides: bool,
) {
    arch::facade(
        g,
        -w / 2.0,
        w / 2.0,
        0.0,
        hh,
        d / 2.0,
        &arch::row_pos(-w / 2.0 + 0.6, w / 2.0 - 0.6, fl, fh, opt),
        doors,
        wall,
        st,
        seed,
    );
    g.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
    arch::facade(
        g,
        -w / 2.0,
        w / 2.0,
        0.0,
        hh,
        d / 2.0,
        &arch::row_pos(-w / 2.0 + 0.6, w / 2.0 - 0.6, fl, fh, &RowOpts { skip: None, ..*opt }),
        &[],
        wall,
        st,
        seed + 7.0,
    );
    g.pop();
    for s in [1.0, -1.0] {
        g.push(0.0, 0.0, 0.0, s * PI / 2.0, 0.0, 0.0, 1.0);
        let wins = if sides && d > 5.0 {
            arch::row_pos(-d / 2.0 + 1.0, d / 2.0 - 1.0, fl, fh, &RowOpts { skip: None, spacing: 3.4, ..*opt })
        } else {
            Vec::new()
        };
        arch::facade(g, -d / 2.0, d / 2.0, 0.0, hh, w / 2.0, &wins, &[], wall, st, seed + 13.0 * s);
        g.pop();
    }
    if let Some(q) = st.quoins {
        for yw in [0.0, PI] {
            g.push(0.0, 0.0, 0.0, yw, 0.0, 0.0, 1.0);
            arch::quoins(g, w / 2.0, d / 2.0, 1.0, 0.25, hh, q);
            arch::quoins(g, -w / 2.0, d / 2.0, -1.0, 0.25, hh, q);
            g.pop();
        }
    }
    if st.band && fl > 1 {
        for f in 1..fl {
            let y = f as f64 * fh - 0.12;
            let b = shade(st.quoins.unwrap_or(wall), 0.94);
            box_a(g, -w / 2.0 - 0.03, y, d / 2.0 - 0.01, w / 2.0 + 0.03, y + 0.12, d / 2.0 + 0.04, b, 4, None);
            box_a(g, -w / 2.0 - 0.03, y, -d / 2.0 - 0.04, w / 2.0 + 0.03, y + 0.12, -d / 2.0 + 0.01, b, 8, None);
            box_a(g, w / 2.0 - 0.01, y, -d / 2.0, w / 2.0 + 0.03, y + 0.12, d / 2.0, b, 16, None);
            box_a(g, -w / 2.0 - 0.03, y, -d / 2.0, -w / 2.0 + 0.01, y + 0.12, d / 2.0, b, 32, None);
        }
    }
}

fn ridge_of(roof: Col) -> Col {
    if roof.s == 9 { AC.ridge_s } else { shade(roof, 0.82) }
}

fn house_a(
    g: &mut Geo,
    r: &mut Rng,
    o: &Item,
    w: f64,
    d: f64,
    fl: f64,
    fh: f64,
    hh: f64,
    wall: Col,
    roof: Col,
    rh: f64,
) -> Vec<P3> {
    let st = arch::style_of(o.num("seed"), wall, "house");
    let seed = seed_of(o) as f64;
    if crate::str_of(o, "roofType") == Some("hip") {
        arch::roof_hip(
            g,
            0.0,
            hh,
            0.0,
            w,
            d,
            rh,
            roof,
            0.35,
            &RoofOpts {
                fascia: Some(st.fascia),
                gutter: Gutter::Col(st.gutter),
                ridge: Some(shade(roof, 0.85)),
                ..RoofOpts::default()
            },
        );
    } else {
        arch::roof_gable(
            g,
            0.0,
            hh,
            0.0,
            w,
            d,
            rh,
            roof,
            Some(wall),
            0.35,
            &RoofOpts {
                fascia: Some(st.fascia),
                gutter: Gutter::Col(st.gutter),
                ridge: Some(ridge_of(roof)),
                ..RoofOpts::default()
            },
        );
    }
    r.f();
    let dx = door_u(o);
    let box_c = if r.f() < 0.4 { Some(pick_col(r, &BOX_COLS)) } else { None };
    let kind = if h01(seed, 41.0) < 0.6 { "panel" } else { "glazed" };
    let fl_n = fl as usize;
    sides_a(
        g,
        w,
        d,
        fl_n,
        fh,
        hh,
        wall,
        &st,
        seed,
        &RowOpts { skip: Some(dx), ..RowOpts::default() },
        &[DoorSpec {
            x0: if arch::scale_refit_on() { dx - arch::door_half_refit() } else { dx - 0.5 },
            x1: if arch::scale_refit_on() { dx + arch::door_half_refit() } else { dx + 0.5 },
            h1: arch::door_head(2.1),
            leaf: c(hex(o.num("door"))),
            kind,
            fan: if kind == "panel" && h01(seed, 42.0) < 0.5 { 0.3 } else { 0.0 },
            hinge_r: h01(seed, 3.0) >= 0.5,
        }],
        true,
    );
    if let Some(bc) = box_c {
        for h in arch::row_pos(-w / 2.0 + 0.6, w / 2.0 - 0.6, 1, fh, &RowOpts { skip: Some(dx), ..RowOpts::default() })
        {
            if h.i % 2 == 0 {
                box_a(
                    g,
                    h.x0 - 0.05,
                    h.y0 - 0.3,
                    d / 2.0 + 0.06,
                    h.x1 + 0.05,
                    h.y0 - 0.08,
                    d / 2.0 + 0.3,
                    C.wood2,
                    0,
                    None,
                );
                g.blob(
                    (h.x0 + h.x1) / 2.0,
                    h.y0 - 0.02,
                    d / 2.0 + 0.18,
                    (h.x1 - h.x0) / 2.0,
                    0.14,
                    0.12,
                    bc,
                    Some(c(0x3a6a2a)),
                );
            }
        }
    }
    if r.f() < 0.35 {
        let fascia = if st.fascia == AC.fascia_b { AC.fascia_b } else { AC.white };
        arch::door_hood(
            g,
            dx,
            if arch::scale_refit_on() { arch::door_head(2.1) + 0.15 } else { 2.25 },
            d / 2.0,
            1.0,
            if st.hood == Some("gable") { "gable" } else { "flat" },
            fascia,
            Some(roof),
        );
    }
    let mut tops = Vec::new();
    let ridge = hh + rh;
    let nch = if crate::str_of(o, "roofType") == Some("hip") {
        1
    } else if r.f() < 0.5 {
        2
    } else {
        1
    };
    for i in 0..nch {
        let cx = if nch == 2 { (if i != 0 { 1.0 } else { -1.0 }) * (w / 2.0 - 0.5) } else { (r.f() - 0.5) * w * 0.5 };
        let cc = if truthy(o, "brickChimney") { pick_col(r, &pal::BRICK) } else { shade(wall, 0.9) };
        let pot = if h01(seed, 44.0 + i as f64) < 0.6 { AC.pot } else { AC.pot2 };
        tops.push(arch::stack_a(g, cx, hh, 0.0, ridge + 0.85, cc, 2, 0.82, 0.58, pot));
    }
    if r.f() < 0.7 {
        let x = -w * 0.3 * if r.f() < 0.5 { 1.0 } else { -1.0 };
        aerial(g, x, ridge - 0.3, 0.0);
    }
    tops
}

/// `terrace(g, r, o)`: a row of 2-4 joined town houses, optionally with shopfronts (and the pub).
pub fn terrace(g: &mut Geo, r: &mut Rng, o: &Item) -> Vec<P3> {
    let n = o.num("units");
    let ow = o.num("w");
    let uw = ow / n;
    let (d, fl) = (o.num("d"), o.num("floors"));
    let fh = 3.0;
    let hh = fl * fh;
    let roof = c(hex(o.num("roof")));
    let base = pick_col(r, &pal::STONE);
    plinth(g, ow, d, o.num("drop"), base);
    let nu = n as usize;
    if arch_on() {
        return terrace_a(g, r, o, nu, uw, d, fl as usize, fh, hh, roof);
    }
    let mut tops = Vec::new();
    for i in 0..nu {
        let x = -ow / 2.0 + uw * (i as f64 + 0.5);
        let wall = pick_col(r, &pal::WALLS);
        let h2 = hh + if r.f() < 0.3 { 0.4 } else { 0.0 };
        g.push(x, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        g.box_(0.0, 0.0, 0.0, uw, h2, d, wall, 1, None);
        r.f();
        if shop_unit(o, i) && truthy(o, "pub") && i == 0 {
            crate::townkit::pub_front(g, r, uw, d, fh);
            windows_z(
                g,
                -uw / 2.0 + 0.4,
                uw / 2.0 - 0.4,
                d / 2.0,
                fl - 1.0,
                fh,
                &WinRow { sill: fh + 0.9, spacing: 2.4, ..WinRow::default() },
            );
        } else if shop_unit(o, i) {
            let sc = pick_col(r, &pal::SHOPS);
            g.quad(
                [-uw / 2.0 + 0.3, 0.5, d / 2.0 + 0.06],
                [uw / 2.0 - 1.5, 0.5, d / 2.0 + 0.06],
                [uw / 2.0 - 1.5, 2.5, d / 2.0 + 0.06],
                [-uw / 2.0 + 0.3, 2.5, d / 2.0 + 0.06],
                C.glass2,
            );
            g.box_(0.0, 2.6, d / 2.0 + 0.1, uw - 0.2, 0.6, 0.2, sc, 1, None);
            g.quad(
                [-uw / 4.0 - 0.8, 2.7, d / 2.0 + 0.22],
                [uw / 4.0 + 0.8, 2.7, d / 2.0 + 0.22],
                [uw / 4.0 + 0.8, 3.1, d / 2.0 + 0.22],
                [-uw / 4.0 - 0.8, 3.1, d / 2.0 + 0.22],
                C.frame,
            );
            g.quad(
                [uw / 2.0 - 1.3, 0.0, d / 2.0 + 0.06],
                [uw / 2.0 - 0.4, 0.0, d / 2.0 + 0.06],
                [uw / 2.0 - 0.4, 2.2, d / 2.0 + 0.06],
                [uw / 2.0 - 1.3, 2.2, d / 2.0 + 0.06],
                sc,
            );
            awning(g, r, uw, d, sc, 0.1);
            windows_z(
                g,
                -uw / 2.0 + 0.4,
                uw / 2.0 - 0.4,
                d / 2.0,
                fl - 1.0,
                fh,
                &WinRow { sill: fh + 0.9, spacing: 2.4, ..WinRow::default() },
            );
        } else {
            let dc = pick_col(r, &pal::DOORS);
            if arch::scale_refit_on() {
                door(g, uw / 2.0 - 1.1, d / 2.0, dc, arch::DOOR_OPEN_W, arch::door_head(2.1));
            } else {
                door(g, uw / 2.0 - 1.1, d / 2.0, dc, 1.0, 2.1);
            }
            windows_z(g, -uw / 2.0 + 0.4, uw / 2.0 - 1.8, d / 2.0, 1.0, fh, &WinRow::default());
            windows_z(
                g,
                -uw / 2.0 + 0.4,
                uw / 2.0 - 0.4,
                d / 2.0,
                fl - 1.0,
                fh,
                &WinRow { sill: fh + 0.9, spacing: 2.4, ..WinRow::default() },
            );
        }
        g.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
        windows_z(g, -uw / 2.0 + 0.4, uw / 2.0 - 0.4, d / 2.0, fl, fh, &WinRow { spacing: 2.6, ..WinRow::default() });
        g.pop();
        g.gable(0.0, h2, 0.0, uw, d, d * 0.42, roof, None, 0.05);
        let bc = pick_col(r, &pal::BRICK);
        chimney(g, uw / 2.0 - 0.2, h2 + d * 0.25, 0.0, bc, 2);
        tops.push([x + uw / 2.0 - 0.2, h2 + d * 0.25 + 1.9, 0.0]);
        if r.f() < 0.5 {
            aerial(g, -uw * 0.2, h2 + d * 0.4, 0.0);
        }
        g.pop();
    }
    for s in [-1.0, 1.0] {
        g.tri(
            [s * ow / 2.0, hh, s * d / 2.0],
            [s * ow / 2.0, hh, -s * d / 2.0],
            [s * ow / 2.0, hh + d * 0.42, 0.0],
            c(pal::WALLS[0]),
        );
    }
    tops
}

/// The shop awning (`if (r() < 0.5) { ... }`): four stripes from the fascia out over the pavement; `zt` is how far
/// proud of the wall its top edge sits (0.1 classic, 0.16 with the architecture).
fn awning(g: &mut Geo, r: &mut Rng, uw: f64, d: f64, sc: Col, zt: f64) {
    if r.f() < 0.5 {
        let ac = if r.f() < 0.5 { sc } else { pick_col(r, &[0x2a5a2a, 0xa02a2a, 0x2a3a7a]) };
        let ac2 = C.white;
        for k in 0..4 {
            let kf = k as f64;
            g.quad(
                [-uw / 2.0 + 0.3 + kf * (uw - 0.6) / 4.0, 2.45, d / 2.0 + 1.5],
                [-uw / 2.0 + 0.3 + (kf + 1.0) * (uw - 0.6) / 4.0, 2.45, d / 2.0 + 1.5],
                [-uw / 2.0 + 0.3 + (kf + 1.0) * (uw - 0.6) / 4.0, 3.0, d / 2.0 + zt],
                [-uw / 2.0 + 0.3 + kf * (uw - 0.6) / 4.0, 3.0, d / 2.0 + zt],
                if k % 2 == 1 { ac } else { ac2 },
            );
        }
    }
}

const SHOP_WORD: [usize; 8] = [5, 7, 4, 9, 6, 8, 3, 10];

fn shop_front_a(g: &mut Geo, uw: f64, d: f64, sc: Col, st: &Style, seed: f64) {
    let zf = d / 2.0;
    let (xx0, xx1, yy0, yy1) = (-uw / 2.0 + 0.3 + 0.008, uw / 2.0 - 1.5 - 0.008, 0.5 + 0.008, 2.5 - 0.008);
    let (zg, zfr) = (zf - 0.12, zf - 0.07);
    arch::reveal(g, arch::Rect { x0: xx0, x1: xx1, y0: yy0, y1: yy1 }, zf, zf - 0.16, shade(sc, 0.8), false);
    g.quad([xx0, yy0, zg], [xx1, yy0, zg], [xx1, yy1, zg], [xx0, yy1, zg], AC.glass);
    box_a(g, xx0 - 0.04, yy0 - 0.07, zg, xx1 + 0.04, yy0, zf + 0.07, shade(sc, 0.9), 4, None);
    box_a(g, -uw / 2.0 + 0.25, 0.25, zf, xx1 + 0.05, yy0 - 0.07, zf + 0.05, sc, 1 | 4, None);
    for (a, b) in [(-uw / 2.0, -uw / 2.0 + 0.26), (uw / 2.0 - 0.26, uw / 2.0)] {
        box_a(g, a, 0.25, zf, b, 2.55, zf + 0.09, sc, 1 | 4, None);
        box_a(g, a - 0.01, 2.4, zf, b + 0.01, 3.05, zf + 0.22, shade(sc, 0.85), 4, None);
    }
    box_a(g, -uw / 2.0 + 0.26, 2.55, zf, uw / 2.0 - 0.26, 3.05, zf + 0.15, sc, 4, None);
    box_a(g, -uw / 2.0 - 0.02, 3.05, zf, uw / 2.0 + 0.02, 3.14, zf + 0.25, shade(sc, 0.7), 4, None);
    arch::trim(g, |g| {
        let f = st.surround.unwrap_or(AC.white);
        let zb = zg;
        let bar2 =
            |g: &mut Geo, x0: f64, y0: f64, x1: f64, y1: f64, z: f64| box_a(g, x0, y0, zb, x1, y1, z, f, 4, None);
        bar2(g, xx0, yy0, xx0 + 0.07, yy1, zfr);
        bar2(g, xx1 - 0.07, yy0, xx1, yy1, zfr);
        bar2(g, xx0, yy1 - 0.07, xx1, yy1, zfr);
        let yt = 2.08;
        let nm = if xx1 - xx0 > 3.0 { 3 } else { 2 };
        bar2(g, xx0, yt - 0.04, xx1, yt + 0.04, zfr);
        for i in 1..nm {
            let x = xx0 + (xx1 - xx0) * i as f64 / nm as f64;
            bar2(g, x - 0.04, yy0, x + 0.04, yy1, zfr);
        }
        for i in 1..nm * 3 {
            let x = xx0 + (xx1 - xx0) * i as f64 / (nm * 3) as f64;
            if i % 3 != 0 {
                bar2(g, x - 0.015, yt + 0.04, x + 0.015, yy1 - 0.07, zg + 0.02);
            }
        }
        let lc = if h01(seed, 51.0) < 0.5 { AC.cream } else { c(0xd8b04a) };
        let nl = SHOP_WORD[(h01(seed, 52.0) * 8.0).floor() as usize];
        let gap: i64 = if h01(seed, 53.0) < 0.5 { (nl / 2) as i64 } else { -1 };
        let nlf = nl as f64;
        let lw = m::min(0.26, (uw - 1.0) / (nlf + 1.0) - 0.06);
        let cx0 = (-uw / 2.0 + uw / 2.0) / 2.0 - (nlf * (lw + 0.06)) / 2.0;
        for k in 0..nl {
            if k as i64 != gap {
                let x = cx0 + k as f64 * (lw + 0.06);
                let h = 0.28 * (0.85 + 0.15 * h01(seed, 60.0 + k as f64));
                box_a(g, x, 2.66, zf + 0.15, x + lw, 2.66 + h, zf + 0.175, lc, 1 | 4, None);
            }
        }
    });
}

fn terrace_a(
    g: &mut Geo,
    r: &mut Rng,
    o: &Item,
    n: usize,
    uw: f64,
    d: f64,
    fl: usize,
    fh: f64,
    hh: f64,
    roof: Col,
) -> Vec<P3> {
    let mut tops = Vec::new();
    let seed = seed_of(o) as f64;
    let ow = o.num("w");
    for i in 0..n {
        let x = -ow / 2.0 + uw * (i as f64 + 0.5);
        let wall = pick_col(r, &pal::WALLS);
        let h2 = hh + if r.f() < 0.3 { 0.4 } else { 0.0 };
        let us = seed + i as f64 * 977.0;
        let st = arch::style_of(us, wall, "terrace");
        g.push(x, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        let upper = arch::row_pos(
            -uw / 2.0 + 0.4,
            uw / 2.0 - 0.4,
            fl - 1,
            fh,
            &RowOpts { sill: fh + 0.9, spacing: 2.4, ..RowOpts::default() },
        );
        let back =
            arch::row_pos(-uw / 2.0 + 0.4, uw / 2.0 - 0.4, fl, fh, &RowOpts { spacing: 2.6, ..RowOpts::default() });
        let wopt = |g: &mut Geo, h: &arch::Win| {
            arch::window_a(
                g,
                h.rect(),
                d / 2.0,
                &arch::WinOpts {
                    wall,
                    frame: st.frame,
                    style: st.win,
                    bars: Some(st.bars),
                    sill: Some(st.sill),
                    head: st.head,
                    head_h: st.head_h,
                    surround: st.surround,
                    seed: us + m::round(h.cx * 10.0) + h.f as f64 * 31.0,
                },
            );
        };
        let shrink =
            |h: &arch::Win| arch::Rect { x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: h.y0 + 0.008, y1: h.y1 - 0.008 };
        r.f();
        if shop_unit(o, i) && truthy(o, "pub") && i == 0 {
            let holes: Vec<arch::Rect> = upper.iter().map(shrink).collect();
            arch::wall_z(g, -uw / 2.0, uw / 2.0, 0.0, h2, d / 2.0, &holes, wall);
            for h in &upper {
                wopt(g, h);
            }
            crate::townkit::pub_front(g, r, uw, d, fh);
        } else if shop_unit(o, i) {
            let sc = pick_col(r, &pal::SHOPS);
            let mut holes = vec![
                arch::Rect { x0: -uw / 2.0 + 0.308, x1: uw / 2.0 - 1.508, y0: 0.508, y1: 2.492 },
                arch::Rect { x0: uw / 2.0 - 1.292, x1: uw / 2.0 - 0.408, y0: 0.25, y1: 2.192 },
            ];
            holes.extend(upper.iter().map(shrink));
            arch::wall_z(g, -uw / 2.0, uw / 2.0, 0.0, h2, d / 2.0, &holes, wall);
            shop_front_a(g, uw, d, sc, &st, us);
            arch::door_a(
                g,
                uw / 2.0 - 1.3,
                uw / 2.0 - 0.4,
                2.2,
                d / 2.0,
                &arch::DoorOpts {
                    wall: shade(sc, 0.8),
                    leaf: sc,
                    frame: Some(sc),
                    kind: "glazed",
                    fan: 0.32,
                    arch: None,
                    step: true,
                    hinge_r: false,
                },
            );
            for h in &upper {
                wopt(g, h);
            }
            awning(g, r, uw, d, sc, 0.16);
        } else {
            let mut wins = arch::row_pos(-uw / 2.0 + 0.4, uw / 2.0 - 1.8, 1, fh, &RowOpts::default());
            wins.extend(upper.iter().copied());
            let leaf = pick_col(r, &pal::DOORS);
            arch::facade(
                g,
                -uw / 2.0,
                uw / 2.0,
                0.0,
                h2,
                d / 2.0,
                &wins,
                &[DoorSpec {
                    x0: if arch::scale_refit_on() { uw / 2.0 - 1.1 - arch::door_half_refit() } else { uw / 2.0 - 1.6 },
                    x1: if arch::scale_refit_on() { uw / 2.0 - 1.1 + arch::door_half_refit() } else { uw / 2.0 - 0.6 },
                    h1: arch::door_head(2.1),
                    leaf,
                    kind: if h01(us, 41.0) < 0.7 { "panel" } else { "glazed" },
                    fan: 0.3,
                    hinge_r: false,
                }],
                wall,
                &st,
                us,
            );
        }
        g.push(0.0, 0.0, 0.0, PI, 0.0, 0.0, 1.0);
        arch::facade(
            g,
            -uw / 2.0,
            uw / 2.0,
            0.0,
            h2,
            d / 2.0,
            &back,
            &[],
            wall,
            &Style { surround: None, ..st },
            us + 5.0,
        );
        g.pop();
        for s in [1.0, -1.0] {
            g.push(0.0, 0.0, 0.0, s * PI / 2.0, 0.0, 0.0, 1.0);
            arch::wall_z(g, -d / 2.0, d / 2.0, 0.0, h2, uw / 2.0, &[], wall);
            g.pop();
        }
        arch::roof_gable(
            g,
            0.0,
            h2,
            0.0,
            uw,
            d,
            d * 0.42,
            roof,
            Some(wall),
            0.3,
            &RoofOpts {
                ov: Some([if i == 0 { 0.25 } else { 0.0 }, if i == n - 1 { 0.25 } else { 0.0 }]),
                fascia: Some(st.fascia),
                gutter: Gutter::Col(st.gutter),
                ridge: Some(ridge_of(roof)),
                pipe_x: Some(if i == 0 { vec![-1.0, 1.0] } else { vec![1.0] }),
                ..RoofOpts::default()
            },
        );
        let bc = pick_col(r, &pal::BRICK);
        let t = arch::stack_a(
            g,
            if i < n - 1 { uw / 2.0 - 0.2 } else { uw / 2.0 - 0.55 },
            h2,
            0.0,
            h2 + d * 0.42 + 0.8,
            bc,
            3,
            0.9,
            0.6,
            AC.pot,
        );
        tops.push([t[0] + x, t[1], t[2]]);
        if r.f() < 0.5 {
            aerial(g, -uw * 0.2, h2 + d * 0.42 - 0.3, 0.0);
        }
        g.pop();
    }
    tops
}

/// `cottage(g, r, o)`: single storey with a steep roof, small windows, often stone.
pub fn cottage(g: &mut Geo, r: &mut Rng, o: &Item) -> Vec<P3> {
    let (w, d) = (o.num("w"), o.num("d"));
    // (native scale refit: the walls 0.3 m taller, so that the eaves clear a 6 ft 6 in door over the raised floor)
    let hh = if arch::scale_refit_on() { arch::COTTAGE_EAVES } else { 2.6 };
    let stone_wall = r.f() < 0.45;
    let wall = if stone_wall { pick_col(r, &pal::STONE) } else { c(hex(o.num("wall"))) };
    let roof = c(roof_hex(o));
    let pc = pick_col(r, &pal::STONE);
    plinth(g, w, d, o.num("drop"), pc);
    if arch_on() {
        let st = arch::style_of(o.num("seed"), wall, "cottage");
        let seed = seed_of(o) as f64;
        let rh = d * 0.72;
        arch::roof_gable(
            g,
            0.0,
            hh,
            0.0,
            w,
            d,
            rh,
            roof,
            Some(wall),
            0.3,
            &RoofOpts {
                fascia: Some(if stone_wall { AC.fascia_b } else { st.fascia }),
                gutter: Gutter::Col(st.gutter),
                ridge: Some(ridge_of(roof)),
                ..RoofOpts::default()
            },
        );
        r.f();
        let dx = door_u(o);
        sides_a(
            g,
            w,
            d,
            1,
            2.6,
            hh,
            wall,
            &Style { quoins: if stone_wall { None } else { st.quoins }, band: false, ..st },
            seed,
            &RowOpts { skip: Some(dx), w: 0.8, h: 0.95, sill: 0.9, spacing: 2.3 },
            &[DoorSpec {
                x0: if arch::scale_refit_on() { dx - arch::door_half_refit() } else { dx - 0.45 },
                x1: if arch::scale_refit_on() { dx + arch::door_half_refit() } else { dx + 0.45 },
                h1: arch::door_head(1.95),
                leaf: c(hex(o.num("door"))),
                kind: if h01(seed, 41.0) < 0.7 { "ledged" } else { "panel" },
                fan: 0.0,
                hinge_r: h01(seed, 3.0) >= 0.5,
            }],
            false,
        );
        if h01(seed, 43.0) < 0.5 {
            arch::door_hood(
                g,
                dx,
                if arch::scale_refit_on() { arch::door_head(1.95) + 0.1 } else { 2.05 },
                d / 2.0,
                0.9,
                "gable",
                if stone_wall { AC.fascia_b } else { AC.white },
                Some(roof),
            );
        }
        let cx = (if r.f() < 0.5 { -1.0 } else { 1.0 }) * (w / 2.0 - 0.45);
        return vec![arch::stack_a(
            g,
            cx,
            hh,
            0.0,
            hh + rh + 0.7,
            if stone_wall { wall } else { shade(wall, 0.9) },
            1,
            0.9,
            0.62,
            AC.pot,
        )];
    }
    g.box_(0.0, 0.0, 0.0, w, hh, d, wall, 1, None);
    g.gable(0.0, hh, 0.0, w, d, d * 0.72, roof, Some(wall), 0.3);
    r.f();
    let dx = door_u(o);
    if arch::scale_refit_on() {
        door(g, dx, d / 2.0, c(hex(o.num("door"))), arch::DOOR_OPEN_W, arch::door_head(1.95));
    } else {
        door(g, dx, d / 2.0, c(hex(o.num("door"))), 0.9, 1.95);
    }
    windows_around(
        g,
        w,
        d,
        1.0,
        2.6,
        &WinRow { skip: dx, w: 0.8, h: 0.95, sill: 0.9, spacing: 2.3, no_sides: true, ..WinRow::default() },
    );
    let cx = (if r.f() < 0.5 { -1.0 } else { 1.0 }) * (w / 2.0 - 0.45);
    chimney(g, cx, hh + d * 0.2, 0.0, wall, 1);
    vec![[cx, hh + d * 0.2 + 1.9, 0.0]]
}

// ------------------------------------------------------------------------------------------- the village

/// `church(g, r, o)`: nave, chancel, west tower with a spire or battlements, churchyard wall and stones.
pub fn church(g: &mut Geo, r: &mut Rng, o: &Item) {
    let stone = pick_col(r, &pal::STONE);
    let roof = pick_col(r, &[0x4b515b, 0x3d424a]);
    let (w, l, hh) = (9.0, 20.0, 7.0);
    plinth(g, l + 8.0, w + 2.0, o.num("drop"), stone);
    g.box_(0.0, 0.0, 0.0, l, hh, w, stone, 1, None);
    g.gable(0.0, hh, 0.0, l, w, w * 0.55, roof, Some(stone), 0.3);
    g.box_(-2.0, 0.0, w / 2.0 + 1.6, 3.4, 3.2, 3.2, stone, 1, None);
    g.gable(-2.0, 3.2, w / 2.0 + 1.6, 3.4, 3.2, 1.6, roof, Some(stone), 0.15);
    g.push(-2.0, 0.0, w / 2.0 + 3.2, 0.0, 0.0, 0.0, 1.0);
    door(g, 0.0, 0.0, c(0x4a2a1a), 1.4, 2.6);
    g.pop();
    g.box_(-l / 2.0 - 3.0, 0.0, 0.0, 6.0, 5.5, 6.5, stone, 1, None);
    g.gable(-l / 2.0 - 3.0, 5.5, 0.0, 6.0, 6.5, 3.0, roof, Some(stone), 0.2);
    let tx = l / 2.0 + 2.5;
    let th = 15.0 + r.f() * 5.0;
    g.box_(tx, 0.0, 0.0, 5.5, th, 5.5, shade(stone, 0.95), 1, None);
    if r.f() < 0.6 {
        let ph = 9.0 + r.f() * 4.0;
        g.pyramid(tx, th, 0.0, 5.7, 5.7, ph, roof);
    } else {
        for i in 0..4 {
            for s in [-1.0, 1.0] {
                let fi = i as f64;
                g.box_(tx + s * 2.5, th, -2.4 + fi * 1.6, 0.6, 0.8, 0.6, stone, 1, None);
                g.box_(tx - 2.4 + fi * 1.6, th, s * 2.5, 0.6, 0.8, 0.6, stone, 1, None);
            }
        }
    }
    for i in 0..5 {
        for s in [-1.0, 1.0] {
            let fi = i as f64;
            g.quad(
                [-l / 2.0 + 2.0 + fi * 3.6, 2.0, s * (w / 2.0 + 0.05)],
                [-l / 2.0 + 2.9 + fi * 3.6, 2.0, s * (w / 2.0 + 0.05)],
                [-l / 2.0 + 2.9 + fi * 3.6, 5.4, s * (w / 2.0 + 0.05)],
                [-l / 2.0 + 2.0 + fi * 3.6, 5.4, s * (w / 2.0 + 0.05)],
                C.glass2,
            );
        }
    }
    g.push(tx + 2.8, 0.0, 0.0, PI / 2.0, 0.0, 0.0, 1.0);
    door(g, 0.0, 0.0, c(0x4a2a1a), 1.6, 3.2);
    g.quad([-0.5, th - 4.0, 0.05], [0.5, th - 4.0, 0.05], [0.5, th - 2.6, 0.05], [-0.5, th - 2.6, 0.05], C.dark);
    g.pop();
    g.push(tx, th - 6.5, 2.76, 0.0, PI / 2.0, 0.0, 1.0);
    g.cyl(0.0, 0.0, 0.0, 0.8, 0.06, 10, C.white, 2, 0.8, None);
    g.pop();
    let (yw, yd) = (l + 16.0, w + 14.0);
    for [x, z, a, ll] in [
        [0.0, yd / 2.0, 0.0, yw],
        [0.0, -yd / 2.0, 0.0, yw],
        [yw / 2.0, 0.0, PI / 2.0, yd],
        [-yw / 2.0, 0.0, PI / 2.0, yd],
    ] {
        g.push(x, 0.0, z, a, 0.0, 0.0, 1.0);
        g.box_(0.0, -0.5, 0.0, ll, 1.4, 0.5, stone, 1, None);
        g.pop();
    }
    for _ in 0..26 {
        let x = -yw / 2.0 + 2.0 + r.f() * (yw - 4.0);
        let z = (if r.f() < 0.5 { 1.0 } else { -1.0 }) * (w / 2.0 + 1.5 + r.f() * (yd / 2.0 - w / 2.0 - 2.2));
        let h = 0.7 + r.f() * 0.5;
        let sc = pick_col(r, &[0x8a8a84, 0x9a968c, 0x6e6e6a]);
        g.box_(x, -0.2, z, 0.5, h, 0.15, sc, 1, None);
    }
}

/// `petrol(g, r, o)`: the 1980 filling station.
pub fn petrol(g: &mut Geo, r: &mut Rng, o: &Item) {
    let brand = pick_col(r, &[0xc8281e, 0x1e5aa8, 0xe0b020, 0x2a7a3a]);
    let wall = c(0xe8e6e0);
    plinth(g, 16.0, 12.0, o.num("drop"), c(0x8a8a86));
    g.box_(0.0, 0.0, -3.5, 7.0, 3.0, 5.0, wall, 1, None);
    g.box_(0.0, 3.0, -3.5, 7.4, 0.5, 5.4, brand, 1, None);
    g.quad([-3.0, 0.4, -0.95], [2.0, 0.4, -0.95], [2.0, 2.4, -0.95], [-3.0, 2.4, -0.95], C.glass2);
    for [x, z] in [[-4.0, 2.0], [4.0, 2.0], [-4.0, 5.0], [4.0, 5.0]] {
        g.cyl(x, 0.0, z, 0.15, 4.4, 6, C.white, 0, 0.15, None);
    }
    g.box_(0.0, 4.4, 3.5, 10.5, 0.7, 5.5, brand, 0, Some(C.white));
    for x in [-2.0, 2.0] {
        g.box_(x, 0.0, 3.5, 0.9, 0.25, 1.6, C.step, 1, None);
        g.box_(x, 0.25, 3.5, 0.6, 1.6, 0.5, C.white, 1, None);
        g.box_(x, 1.85, 3.5, 0.62, 0.3, 0.52, brand, 1, None);
    }
    g.cyl(7.0, 0.0, 5.5, 0.12, 5.5, 6, C.metal, 0, 0.12, None);
    g.box_(7.0, 5.5, 5.5, 1.8, 1.6, 0.2, brand, 0, Some(C.white));
}

/// `hall(g, r, o)`: village hall / chapel / school, a long single storey.
pub fn hall(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d) = (o.num("w"), o.num("d"));
    let wall = c(hex(o.num("wall")));
    let roof = c(roof_hex(o));
    let pc = pick_col(r, &pal::STONE);
    plinth(g, w, d, o.num("drop"), pc);
    if arch_on() {
        let st = arch::style_of(o.num("seed"), wall, "hall");
        let seed = seed_of(o) as f64;
        arch::roof_gable(
            g,
            0.0,
            3.6,
            0.0,
            w,
            d,
            d * 0.4,
            roof,
            Some(wall),
            0.4,
            &RoofOpts {
                fascia: Some(st.fascia),
                gutter: Gutter::Col(st.gutter),
                ridge: Some(ridge_of(roof)),
                ..RoofOpts::default()
            },
        );
        sides_a(
            g,
            w,
            d,
            1,
            3.6,
            3.6,
            wall,
            &Style { win: "case", band: false, ..st },
            seed,
            &RowOpts { skip: Some(0.0), w: 1.4, h: 1.7, spacing: 3.2, ..RowOpts::default() },
            &[DoorSpec {
                x0: -0.8,
                x1: 0.8,
                h1: 2.4,
                leaf: c(hex(o.num("door"))),
                kind: "panel",
                fan: 0.3,
                hinge_r: false,
            }],
            false,
        );
        arch::door_hood(g, 0.0, 2.55, d / 2.0, 1.6, "gable", st.fascia, Some(roof));
        return;
    }
    g.box_(0.0, 0.0, 0.0, w, 3.6, d, wall, 1, None);
    g.gable(0.0, 3.6, 0.0, w, d, d * 0.4, roof, Some(wall), 0.4);
    door(g, 0.0, d / 2.0, c(hex(o.num("door"))), 1.6, 2.4);
    // (skip: 0 is falsy in windowsZ: the classic hall keeps the front window over its door, as the JS)
    windows_around(
        g,
        w,
        d,
        1.0,
        3.6,
        &WinRow { skip: 0.0, w: 1.4, h: 1.7, spacing: 3.2, no_sides: true, ..WinRow::default() },
    );
}

// ------------------------------------------------------------------------------------------- the farm

/// `barn(g, r, o)`.
pub fn barn(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d) = (o.num("w"), o.num("d"));
    let hh = crate::or(o.num("h"), 5.5);
    let tin = r.f() < 0.5;
    let wall = if tin { pick_col(r, &[0x7a3a2a, 0x8a8a84, 0x4a5a4a]) } else { pick_col(r, &pal::STONE) };
    let roof = pick_col(r, &[0x7a3a2a, 0x7d8288, 0x5a5f66, 0x6a4a3a]);
    plinth(g, w, d, o.num("drop"), c(0x8a857a));
    g.box_(0.0, 0.0, 0.0, w, hh, d, wall, 1, None);
    g.gable(0.0, hh, 0.0, w, d, d * 0.32, roof, Some(wall), 0.3);
    g.quad(
        [-2.2, 0.0, d / 2.0 + 0.05],
        [2.2, 0.0, d / 2.0 + 0.05],
        [2.2, 4.2, d / 2.0 + 0.05],
        [-2.2, 4.2, d / 2.0 + 0.05],
        if tin { shade(wall, 0.7) } else { C.wood },
    );
    if tin {
        let n = (w / 2.0).floor();
        let mut i = 0.0;
        while i < n {
            g.quad(
                [-w / 2.0 + i * 2.0 + 0.95, 0.0, d / 2.0 + 0.02],
                [-w / 2.0 + i * 2.0 + 1.05, 0.0, d / 2.0 + 0.02],
                [-w / 2.0 + i * 2.0 + 1.05, hh, d / 2.0 + 0.02],
                [-w / 2.0 + i * 2.0 + 0.95, hh, d / 2.0 + 0.02],
                shade(wall, 0.8),
            );
            i += 1.0;
        }
    }
}

/// `openShed(g, r, o)`: Dutch barn / implement shed.
pub fn open_shed(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d, drop) = (o.num("w"), o.num("d"), o.num("drop"));
    let hh = 4.5;
    let roof = pick_col(r, &[0x7a3a2a, 0x7d8288, 0x5a5f66]);
    for i in 0..=3 {
        for s in [-1.0, 1.0] {
            g.box_(-w / 2.0 + i as f64 * w / 3.0, -drop, s * d / 2.0, 0.3, hh + drop, 0.3, C.metal, 1, None);
        }
    }
    g.gable(0.0, hh, 0.0, w, d, 1.2, roof, None, 0.3);
    if r.f() < 0.6 {
        for i in 0..5 {
            for k in 0..2 {
                g.box_(
                    -w / 2.0 + 1.2 + i as f64 * (w - 2.4) / 4.0,
                    k as f64 * 1.0,
                    0.0,
                    1.6,
                    1.0,
                    d - 1.4,
                    c(0xc8b060),
                    1,
                    None,
                );
            }
        }
    }
}

/// `silo(g, r, o)`.
pub fn silo(g: &mut Geo, r: &mut Rng, o: &Item) {
    let cc = pick_col(r, &[0x9aa0a6, 0x5a6a5a, 0x7a4a3a]);
    let drop = o.num("drop");
    g.cyl(0.0, -drop, 0.0, 2.2, 11.0 + drop, 10, cc, 0, 2.2, None);
    g.cyl(0.0, 11.0, 0.0, 2.2, 1.6, 10, shade(cc, 0.85), 0, 0.3, None);
    g.strut([2.3, 0.0, 0.0], [2.3, 12.0, 0.0], 0.08, C.metal);
}

/// `bales(g, r, n, color)`.
pub fn bales(g: &mut Geo, _r: &mut Rng, n: usize, color: Option<u32>) {
    for i in 0..n {
        g.cyl_x(
            i as f64 * 1.6 - n as f64 * 0.8,
            0.75,
            0.0,
            0.75,
            1.2,
            8,
            c(color.unwrap_or(0xc0a050)),
            Some(c(0xa08a40)),
        );
    }
}

/// `tractor(g, r)`: a 1980 tractor.
pub fn tractor(g: &mut Geo, r: &mut Rng) {
    let b = pick_col(r, &[0xb0281e, 0x2a4a8a, 0x3a6a2a, 0xc8a020]);
    let t = C.black;
    g.box_(0.0, 0.8, 0.6, 1.0, 0.9, 2.2, b, 1, None);
    g.box_(0.0, 1.6, -0.6, 1.3, 1.2, 1.2, b, 1, None);
    g.box_(0.0, 2.8, -0.6, 1.4, 0.1, 1.3, C.white, 0, None);
    for [x, z, rr] in [[0.85, -0.7, 0.75], [-0.85, -0.7, 0.75], [0.7, 1.3, 0.42], [-0.7, 1.3, 0.42]] {
        g.push(x, rr, z, 0.0, 0.0, PI / 2.0, 1.0);
        g.cyl(0.0, -0.22, 0.0, rr, 0.44, 8, t, 3, rr, Some(C.metal));
        g.pop();
    }
}

// ------------------------------------------------------------------------------------------- harbour and coast

/// `pier(g, r, len, seaY0 = -4)`: a timber pier on piles along local +z, deck at y = 0.
pub fn pier(g: &mut Geo, _r: &mut Rng, len: f64, sea_y0: f64) {
    let deck = c(0x7a6248);
    let pile = c(0x4a3a2a);
    let w = 3.0;
    let mut z = 0.0;
    while z < len {
        g.box_(0.0, -0.25, z + 2.0, w, 0.25, 4.0, deck, 0, None);
        for s in [-1.0, 1.0] {
            g.cyl(s * (w / 2.0 - 0.15), sea_y0, z + 4.0, 0.16, -sea_y0 + 0.6, 6, pile, 0, 0.16, None);
        }
        z += 4.0;
    }
    let mut z = 0.0;
    while z < len {
        for s in [-1.0, 1.0] {
            g.cyl(s * (w / 2.0 - 0.2), 0.0, z + 2.0, 0.12, 0.45, 5, C.black, 2, 0.12, None);
        }
        z += 8.0;
    }
    g.box_(0.0, -0.25, len + 1.5, w + 4.0, 0.25, 3.0, deck, 0, None);
    for s in [-1.0, 1.0] {
        g.cyl(s * (w / 2.0 + 1.8), sea_y0, len + 2.8, 0.18, -sea_y0 + 0.6, 6, pile, 0, 0.18, None);
    }
}

/// `quayWall(g, r, rad, h, faceA)`: a stone harbour wall round the quay disc.
pub fn quay_wall(g: &mut Geo, _r: &mut Rng, rad: f64, h: f64, face_a: f64) {
    let stone = c(0x8a857a);
    for i in -4..=4 {
        let a = face_a + i as f64 * 0.18;
        let (x, z) = (m::cos(a) * rad, m::sin(a) * rad);
        g.push(x, 0.0, z, -a, 0.0, 0.0, 1.0);
        g.box_(0.0, -h, 0.0, 1.2, h + 0.35, rad * 0.19, stone, 1, None);
        g.pop();
    }
}

/// `boatShed(g, r, o)`.
pub fn boat_shed(g: &mut Geo, r: &mut Rng, o: &Item) {
    let (w, d) = (6.0, 10.0);
    let wall = pick_col(r, &[0x5a3a2a, 0x3a4a5a, 0x7a2a22, 0xd8d0c0]);
    let roof = pick_col(r, &[0x3d424a, 0x7a3a2a]);
    plinth(g, w, d, o.num("drop"), c(0x8a857a));
    g.box_(0.0, 0.0, 0.0, w, 3.6, d, wall, 1, None);
    g.gable(0.0, 3.6, 0.0, w, d, 1.6, roof, Some(wall), 0.25);
    g.quad(
        [-2.0, 0.0, d / 2.0 + 0.05],
        [2.0, 0.0, d / 2.0 + 0.05],
        [2.0, 3.0, d / 2.0 + 0.05],
        [-2.0, 3.0, d / 2.0 + 0.05],
        shade(wall, 0.6),
    );
}

/// `lobsterPots(g, r, n)`.
pub fn lobster_pots(g: &mut Geo, r: &mut Rng, n: usize) {
    for i in 0..n {
        let cc = pick_col(r, &[0x6a5a3a, 0x3a5a6a, 0x8a3a2a]);
        g.box_((i % 4) as f64 * 0.7, (i / 4) as f64 * 0.45, (i / 8) as f64 * 0.7, 0.6, 0.42, 0.6, cc, 1, None);
    }
}

/// `lighthouse(g, r, o)`: returns `{ lamp }`.
pub fn lighthouse(g: &mut Geo, r: &mut Rng, o: &Item) -> P3 {
    let hh = crate::or(o.num("h"), 18.0);
    let drop = o.num("drop");
    let wht = c(0xf0eee8);
    let red = c(0xb02a22);
    g.cyl(0.0, -drop, 0.0, 2.6, drop + 0.5, 12, c(0x9a958a), 2, 2.6, None);
    g.cyl(0.0, 0.5, 0.0, 2.2, hh * 0.4, 12, wht, 0, 1.95, None);
    g.cyl(0.0, 0.5 + hh * 0.4, 0.0, 1.95, hh * 0.2, 12, red, 0, 1.8, None);
    g.cyl(0.0, 0.5 + hh * 0.6, 0.0, 1.8, hh * 0.4, 12, wht, 0, 1.6, None);
    let top = 0.5 + hh;
    g.cyl(0.0, top, 0.0, 2.3, 0.3, 12, C.black, 3, 2.3, None);
    g.cyl(0.0, top + 0.3, 0.0, 1.1, 1.8, 8, c(0xd8f0f8), 0, 1.1, None);
    g.cyl(0.0, top + 2.1, 0.0, 1.3, 1.0, 8, red, 2, 0.15, None);
    for i in 0..12 {
        let a = i as f64 / 12.0 * PI * 2.0;
        g.strut(
            [m::cos(a) * 2.2, top + 0.3, m::sin(a) * 2.2],
            [m::cos(a) * 2.2, top + 1.2, m::sin(a) * 2.2],
            0.05,
            C.black,
        );
    }
    g.push(5.5, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
    let ck = Item::new("", f64::NAN, f64::NAN)
        .n("w", 6.0)
        .n("d", 5.0)
        .n("wall", 0xf0eee8 as f64)
        .n("roof", 0x3d424a as f64)
        .n("door", 0x2a4a7a as f64)
        .n("drop", drop);
    cottage(g, r, &ck);
    g.pop();
    [0.0, top + 1.2, 0.0]
}

// ------------------------------------------------------------------------------------------- infrastructure

/// `mast(g, r, o)`: a guyed radio / TV mast; returns `{ top, guys }`.
pub fn mast(g: &mut Geo, _r: &mut Rng, o: &Item) -> (P3, [f64; 3]) {
    let hh = crate::or(o.num("h"), 70.0);
    let s = 1.0;
    let bands = 7;
    let red = c(0xc0281e);
    let wht = c(0xeeeeea);
    let drop = o.num("drop");
    for i in 0..bands {
        let y0 = hh * i as f64 / bands as f64;
        let y1 = hh * (i + 1) as f64 / bands as f64;
        let cc = if i % 2 == 1 { wht } else { red };
        for k in 0..3 {
            let a0 = k as f64 * 2.094;
            let a1 = a0 + 2.094;
            g.strut([m::cos(a0) * s, y0, m::sin(a0) * s], [m::cos(a0) * s, y1, m::sin(a0) * s], 0.12, cc);
            g.strut([m::cos(a0) * s, y0, m::sin(a0) * s], [m::cos(a1) * s, y1, m::sin(a1) * s], 0.05, cc);
        }
    }
    g.box_(0.0, -drop, 0.0, 3.0, drop, 3.0, c(0x8a8a86), 1, None);
    g.push(7.0, 0.0, 4.0, 0.0, 0.0, 0.0, 1.0);
    g.box_(0.0, -drop, 0.0, 4.0, drop + 2.6, 3.0, c(0xc8c4b8), 1, None);
    g.box_(0.0, 2.6, 0.0, 4.3, 0.2, 3.3, C.dark, 0, None);
    g.pop();
    ([0.0, hh, 0.0], [0.3 * hh, 0.6 * hh, 0.9 * hh])
}

pub fn phone_box(g: &mut Geo) {
    g.box_(0.0, 0.0, 0.0, 0.95, 2.5, 0.95, C.red, 1, None);
    g.box_(0.0, 2.5, 0.0, 1.05, 0.2, 1.05, C.red, 0, None);
    for i in 0..4 {
        g.push(0.0, 0.0, 0.0, i as f64 * PI / 2.0, 0.0, 0.0, 1.0);
        g.quad([-0.35, 0.9, 0.49], [0.35, 0.9, 0.49], [0.35, 2.2, 0.49], [-0.35, 2.2, 0.49], C.glass2);
        g.pop();
    }
}
pub fn bus_shelter(g: &mut Geo) {
    let cc = c(0x4a6a5a);
    g.box_(0.0, 0.0, -0.7, 3.0, 2.3, 0.1, cc, 1, None);
    for x in [-1.5, 1.5] {
        g.box_(x, 0.0, 0.0, 0.1, 2.3, 1.4, cc, 1, None);
    }
    g.box_(0.0, 2.3, 0.0, 3.2, 0.12, 1.6, cc, 0, None);
    g.cyl(2.2, 0.0, 0.8, 0.05, 2.5, 5, C.metal, 0, 0.05, None);
    g.cyl(2.2, 2.5, 0.8, 0.3, 0.05, 8, c(0xd8b030), 2, 0.3, None);
}
pub fn memorial(g: &mut Geo, _r: &mut Rng) {
    let s = c(0x9a958a);
    g.box_(0.0, -0.3, 0.0, 2.6, 0.6, 2.6, s, 1, None);
    g.box_(0.0, 0.3, 0.0, 1.6, 0.5, 1.6, s, 1, None);
    g.box_(0.0, 0.8, 0.0, 0.7, 3.2, 0.7, shade(s, 1.08), 1, None);
    g.box_(0.0, 3.4, 0.0, 1.6, 0.35, 0.35, s, 0, None);
}
pub fn bench(g: &mut Geo) {
    g.box_(0.0, 0.42, 0.0, 1.6, 0.06, 0.45, C.wood2, 0, None);
    g.box_(0.0, 0.5, -0.22, 1.6, 0.45, 0.05, C.wood2, 0, None);
    for x in [-0.7, 0.7] {
        g.box_(x, 0.0, 0.0, 0.06, 0.42, 0.45, C.black, 1, None);
    }
}
pub fn lamp(g: &mut Geo) {
    g.cyl(0.0, 0.0, 0.0, 0.07, 5.5, 5, c(0x3a4a3a), 0, 0.07, None);
    g.strut([0.0, 5.4, 0.0], [0.0, 5.6, 1.1], 0.06, c(0x3a4a3a));
    g.box_(0.0, 5.35, 1.15, 0.35, 0.18, 0.6, c(0xe8e4c8), 0, None);
}
pub fn road_sign(g: &mut Geo, r: &mut Rng) {
    g.cyl(0.0, 0.0, 0.0, 0.05, 2.2, 5, C.metal, 0, 0.05, None);
    let bc = if r.f() < 0.5 { C.white } else { c(0x1e4a8a) };
    g.box_(0.0, 2.2, 0.0, 1.4, 0.45, 0.05, bc, 0, None);
    g.box_(0.0, 2.0, 0.03, 0.05, 0.08, 0.06, C.dark, 0, None);
}
pub fn post_box(g: &mut Geo) {
    g.cyl(0.0, 0.0, 0.0, 0.3, 1.5, 8, C.red, 2, 0.3, None);
    g.box_(0.0, 1.1, 0.27, 0.35, 0.06, 0.05, C.black, 0, None);
}
/// `laundry(g, r, len = 6)`: a washing line between two posts.
pub fn laundry(g: &mut Geo, r: &mut Rng, len: f64) {
    g.cyl(-len / 2.0, 0.0, 0.0, 0.05, 2.1, 4, C.wood, 0, 0.05, None);
    g.cyl(len / 2.0, 0.0, 0.0, 0.05, 2.1, 4, C.wood, 0, 0.05, None);
    g.strut([-len / 2.0, 2.0, 0.0], [len / 2.0, 2.0, 0.0], 0.02, C.white);
    let mut x = -len / 2.0 + 0.6;
    while x < len / 2.0 - 0.5 {
        let w = 0.35 + r.f() * 0.45;
        let h = 0.4 + r.f() * 0.6;
        let cc = pick_col(r, &[0xf0f0ea, 0xd8e4f0, 0xc84a3a, 0x3a5a9a, 0xe8d06a, 0x6a9a5a, 0xe8b8c8, 0xf0f0ea]);
        g.quad([x, 2.0 - h, 0.0], [x + w, 2.0 - h, 0.0], [x + w, 2.0, 0.0], [x, 2.0, 0.0], cc);
        g.quad([x + w, 2.0 - h, 0.0], [x, 2.0 - h, 0.0], [x, 2.0, 0.0], [x + w, 2.0, 0.0], cc);
        x += w;
        x += 0.55 + r.f() * 0.4;
    }
}
pub fn shed(g: &mut Geo, r: &mut Rng, o: &Item) {
    let cc = pick_col(r, &[0x5a4a32, 0x3a5a3a, 0x6a6a5a]);
    let drop = o.num("drop");
    g.box_(0.0, -drop, 0.0, 2.2, 2.0 + drop, 2.6, cc, 1, None);
    g.gable(0.0, 2.0, 0.0, 2.2, 2.6, 0.5, c(0x3a3a3a), Some(cc), 0.1);
}
pub fn woodpile(g: &mut Geo, _r: &mut Rng) {
    for i in 0..3 {
        g.cyl_x(0.0, 0.25 + i as f64 * 0.4, 0.0, 0.22, 2.2, 5, C.wood2, Some(c(0xb89a6a)));
    }
}
pub fn garage_box(g: &mut Geo, r: &mut Rng, o: &Item) {
    let cc = pick_col(r, &pal::WALLS);
    let drop = o.num("drop");
    g.box_(0.0, -drop, 0.0, 3.2, 2.5 + drop, 5.5, cc, 1, None);
    g.box_(0.0, 2.5, 0.0, 3.4, 0.15, 5.7, C.dark, 0, None);
    let dc = pick_col(r, &[0xd8d8d0, 0x5a7a5a, 0x7a5a3a]);
    g.quad([-1.3, 0.0, 2.77], [1.3, 0.0, 2.77], [1.3, 2.1, 2.77], [-1.3, 2.1, 2.77], dc);
}

// ------------------------------------------------------------------------------------------- vehicles (static)

/// `car(g, r, paint, kind)`: a parked 1980 car (the first kit; chunkgen draws townkit's car2).
pub fn car(g: &mut Geo, r: &mut Rng, paint: u32, kind: Option<&str>) {
    let p = c(paint);
    let k = match kind {
        Some(k) if !k.is_empty() => k,
        _ => r.pick(&["saloon", "hatch", "estate", "saloon"]),
    };
    let l = if k == "hatch" { 3.7 } else { 4.3 };
    let wb = l * 0.6;
    g.box_(0.0, 0.3, 0.0, 1.66, 0.62, l, p, 1, None);
    let rl = if k == "saloon" {
        l * 0.48
    } else if k == "hatch" {
        l * 0.52
    } else {
        l * 0.62
    };
    let rz = if k == "saloon" {
        -0.1
    } else if k == "hatch" {
        -0.35
    } else {
        -0.45
    };
    g.box_(0.0, 0.92, rz, 1.5, 0.5, rl, C.glass2, 1, None);
    g.box_(0.0, 1.42, rz, 1.46, 0.05, rl - 0.2, p, 0, None);
    for [x, z] in [[0.75, wb / 2.0], [-0.75, wb / 2.0], [0.75, -wb / 2.0], [-0.75, -wb / 2.0]] {
        g.push(x, 0.31, z, 0.0, 0.0, PI / 2.0, 1.0);
        g.cyl(0.0, -0.1, 0.0, 0.31, 0.2, 7, C.black, 0, 0.31, None);
        g.pop();
    }
    g.box_(0.0, 0.38, l / 2.0 + 0.03, 1.6, 0.12, 0.06, C.metal, 0, None);
    g.box_(0.0, 0.38, -l / 2.0 - 0.03, 1.6, 0.12, 0.06, C.metal, 0, None);
    for x in [-0.55, 0.55] {
        g.box_(x, 0.6, l / 2.0 + 0.01, 0.3, 0.16, 0.04, c(0xf0f0e0), 0, None);
        g.box_(x, 0.6, -l / 2.0 - 0.01, 0.3, 0.14, 0.04, C.red, 0, None);
    }
}
