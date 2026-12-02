//! `game/js/world/airbasemesh.js` `buildAirbase`: the air base's pavement, markings (FAA / AFR 88-16 1980 precision
//! runway), buildings, fixtures, perimeter fence and lamps, drawn from the layout `ngc_world::airbase` plans, with
//! the lived-in world's kit. RenderKit surface on (`RKS`, the game's default): the base buildings with real openings
//! (arch.js), the transient row's bin revetments and the gate's sandbags. The classic `?rk=0` building boxes are not
//! ported (findings).
//!
//! Output: [`AirbaseGeo`] (the five Geo builds and the lamps), and [`AirbaseGeo::to_model`] for the `ngc_geo::Model`
//! the JS puts in the scene (six objects: pavement, markings, buildings, fixtures, fence, the instanced lamps).

use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};
use std::sync::LazyLock;

use ngc_core::jsmath as m;
use ngc_core::three::{Color, Matrix4, Vector3};
use ngc_geo::primitives::sphere_geometry;
use ngc_geo::worldkit::{Col, Geo, GeoBuild, SURF, col, shade, surf};
use ngc_geo::{Material, MaterialKind, Model, Side};
use ngc_world::airbase::{AB_BUILDINGS, AB_SLOTS, AB_TANKS, Airbase, Building, BuildingType, FT, Paved, ab};

use crate::Rng;
use crate::arch::{self, DoorOpts, Rect, WinOpts, box_a, reveal, wall_z, window_a};
use crate::gfx::{WorldMat, geo_from, ground_material, world_material};
use crate::structures::bag_wall;

type P3 = [f64; 3];

struct Pal {
    rwy: Col,
    twy: Col,
    ramp: Col,
    floor: Col,
    ovr: Col,
    shoulder: Col,
    rubber: Col,
    joint: Col,
    joint_t: Col,
    white: Col,
    yellow: Col,
    wall: Col,
    wall2: Col,
    core: Col,
    concrete: Col,
    conc2: Col,
    roof_d: Col,
    metal: Col,
    metal2: Col,
    metal_d: Col,
    red: Col,
    glass: Col,
    glass_l: Col,
    frame: Col,
    tank: Col,
    earth: Col,
    orange: Col,
    lamp: Col,
    sign: Col,
    corr: Col,
    corr_d: Col,
    steel_w: Col,
}

static C: LazyLock<Pal> = LazyLock::new(|| {
    let c = |h: u32| col(h, 1.0);
    Pal {
        rwy: c(0x8e8b84),
        twy: c(0x9a978e),
        ramp: c(0xa8a49a),
        floor: c(0x8a8780),
        ovr: c(0x4c4d50),
        shoulder: c(0x5e5c5a),
        rubber: c(0x5e5c5a),
        joint: c(0x76736c),
        joint_t: c(0x86847c),
        white: c(0xe8e6dc),
        yellow: c(0xd8b84a),
        wall: c(0xd9c79a),
        wall2: c(0xe8e0c8),
        core: c(0xc8c4b0),
        concrete: c(0xa8a49a),
        conc2: c(0x9a958a),
        roof_d: c(0x575d66),
        metal: c(0x9aa0a6),
        metal2: c(0x7c8186),
        metal_d: c(0x6c7276),
        red: c(0x8a2a1a),
        glass: c(0x2b3846),
        glass_l: c(0x3d4e5c),
        frame: c(0x18191a),
        tank: c(0xe8e6e0),
        earth: c(0x6e6a52),
        orange: col(0xd8b84a, 1.0),
        lamp: c(0x9aa0a6),
        sign: c(0x1c1c1e),
        corr: surf(c(0x8d9296), SURF::CORRUGATED),
        corr_d: surf(c(0x6f7478), SURF::CORRUGATED),
        steel_w: c(0x9a9c98),
    }
});

/// 3 x 5 block digits, rows top to bottom.
const DIG: [&str; 10] = [
    "111101101101111",
    "010010010010010",
    "111001111100111",
    "111001111001111",
    "101101111001001",
    "111100111001111",
    "111100111101111",
    "111001001001001",
    "111101111101111",
    "111101111001111",
];
#[inline]
fn dig(d: u32, k: usize) -> bool {
    DIG[d as usize].as_bytes()[k] == b'1'
}

const WHITE: u32 = 0xfff4dc;
const YEL: u32 = 0xffc23a;
const GRN: u32 = 0x3dff6a;
const RED: u32 = 0xff3020;
const BLU: u32 = 0x2f6bff;

/// A lamp: world position and its sRGB colour (`[x, y, z, hex]`).
pub type Light = (P3, u32);

/// What buildAirbase draws, before it becomes meshes.
#[derive(Clone, Debug)]
pub struct AirbaseGeo {
    pub pavement: GeoBuild,
    pub markings: GeoBuild,
    pub buildings: GeoBuild,
    pub fixtures: GeoBuild,
    /// the chain-link panels (drawn without vertex colours)
    pub fence: GeoBuild,
    pub lights: Vec<Light>,
}

struct Ctx<'a> {
    l: &'a Airbase,
    e: f64,
}

impl Ctx<'_> {
    /// `w(u, v, y)`: the world point of field coordinates (u along the runway, v across), y above the field.
    fn w(&self, u: f64, v: f64, y: f64) -> P3 {
        let (x, z) = self.l.to_w(u, v);
        [x, self.e + y, z]
    }
    fn flat(&self, g: &mut Geo, pts: [[f64; 2]; 4], y: f64, c: Col) {
        g.up_w(
            self.w(pts[0][0], pts[0][1], y),
            self.w(pts[1][0], pts[1][1], y),
            self.w(pts[2][0], pts[2][1], y),
            self.w(pts[3][0], pts[3][1], y),
            c,
        );
    }
    fn rect(&self, g: &mut Geo, u0: f64, u1: f64, v0: f64, v1: f64, y: f64, c: Col) {
        self.flat(g, [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], y, c);
    }
    fn strip(&self, g: &mut Geo, u: f64, v: f64, du: f64, dv: f64, l: f64, wd: f64, y: f64, c: Col) {
        let (ex, ev, px, pv) = (du * l / 2.0, dv * l / 2.0, -dv * wd / 2.0, du * wd / 2.0);
        self.flat(
            g,
            [
                [u - ex - px, v - ev - pv],
                [u + ex - px, v + ev - pv],
                [u + ex + px, v + ev + pv],
                [u - ex + px, v - ev + pv],
            ],
            y,
            c,
        );
    }
}

/// `buildAirbase(L)`: the field's geometry and lamps.
pub fn build_airbase(l: &Airbase) -> AirbaseGeo {
    let cx = Ctx { l, e: l.e };
    let e = l.e;
    let r_ = ab::RWY_L / 2.0;
    let w_ = ab::RWY_W / 2.0;
    let t_ = ab::TWY_W / 2.0;
    let tv = ab::TWY_V;
    let yaw_b = m::atan2(l.nx, l.nz);
    let side_sign = m::sign(-l.az * l.nx + l.ax * l.nz);

    // ---------------------------------------------------------------------------------------------- pavement
    let mut p = Geo::new();
    for &(kind, u0, u1, v0, v1) in &l.paved {
        let c = match kind {
            Paved::Runway => C.rwy,
            Paved::Overrun => C.ovr,
            Paved::Taxiway => C.twy,
            Paved::Ramp => C.ramp,
            _ => C.floor,
        };
        let n = m::max(1.0, ((u1 - u0) / 250.0).ceil());
        let mut i = 0.0;
        while i < n {
            cx.rect(&mut p, u0 + (u1 - u0) * i / n, u0 + (u1 - u0) * (i + 1.0) / n, v0, v1, 0.06, c);
            i += 1.0;
        }
    }
    for &cu in &l.connectors {
        for s in [-1.0, 1.0] {
            cx.flat(
                &mut p,
                [[cu + s * t_, w_], [cu + s * (t_ + 18.0), w_], [cu + s * t_, w_ + 18.0], [cu + s * t_, w_ + 18.0]],
                0.055,
                C.twy,
            );
            cx.flat(
                &mut p,
                [
                    [cu + s * t_, tv - t_],
                    [cu + s * t_, tv - t_ - 18.0],
                    [cu + s * (t_ + 18.0), tv - t_],
                    [cu + s * (t_ + 18.0), tv - t_],
                ],
                0.055,
                C.twy,
            );
        }
    }
    cx.rect(&mut p, -r_ + 18.0, r_ - 18.0, tv - t_ - 3.0, tv - t_, 0.05, C.shoulder);
    cx.rect(&mut p, -r_ + 18.0, r_ - 18.0, tv + t_, tv + t_ + 3.0, 0.05, C.shoulder);
    cx.rect(&mut p, -1000.0, 640.0, 520.0, 530.0, 0.05, C.ramp);
    cx.rect(&mut p, -158.0, -142.0, 530.0, 712.0, 0.05, C.twy);
    cx.rect(&mut p, 230.0, 400.0, 570.0, 580.0, 0.05, C.twy);
    cx.rect(&mut p, 30.0, 50.0, 530.0, 559.0, 0.05, C.ramp);

    // ---------------------------------------------------------------------------------------------- markings
    let mut mk = Geo::new();
    let y1 = 0.1;
    let mut u = -r_ + 7.62;
    while u < r_ {
        cx.rect(&mut mk, u - 0.04, u + 0.04, -w_, w_, 0.085, C.joint_t);
        u += 7.62;
    }
    let mut v = -w_ + 7.62;
    while v < w_ {
        cx.rect(&mut mk, -r_, r_, v - 0.04, v + 0.04, 0.085, C.joint_t);
        v += 7.62;
    }
    let mut u = -r_ + 18.0 + 7.62;
    while u < r_ - 18.0 {
        cx.rect(&mut mk, u - 0.04, u + 0.04, tv - t_, tv + t_, 0.085, C.joint);
        u += 7.62;
    }
    let mut u = ab::APRON_U0 + 7.62;
    while u < ab::APRON_U1 {
        cx.rect(&mut mk, u - 0.04, u + 0.04, tv + t_, ab::APRON_V1, 0.085, C.joint);
        u += 7.62;
    }
    let mut v = tv + t_ + 7.62;
    while v < ab::APRON_V1 {
        cx.rect(&mut mk, ab::APRON_U0, ab::APRON_U1, v - 0.04, v + 0.04, 0.085, C.joint);
        v += 7.62;
    }
    // rubber deposits: per-corner colours, written straight into the Geo's arrays
    for en in &l.ends {
        let a = en.u + en.dir * 130.0;
        let b = en.u + en.dir * 900.0;
        for (v0, v1, c0, c1) in
            [(-13.0, -5.0, C.rwy, C.rubber), (-5.0, 5.0, C.rubber, C.rubber), (5.0, 13.0, C.rubber, C.rwy)]
        {
            let pa = cx.w(a, v0, 0.09);
            let pb = cx.w(b, v0, 0.09);
            let pc = cx.w(b, v1, 0.09);
            let pd = cx.w(a, v1, 0.09);
            let mut tri = |pp: P3, mut q: P3, mut r: P3, cp: Col, mut cq: Col, mut cr: Col| {
                let ny = (q[2] - pp[2]) * (r[0] - pp[0]) - (q[0] - pp[0]) * (r[2] - pp[2]);
                if ny < 0.0 {
                    std::mem::swap(&mut q, &mut r);
                    std::mem::swap(&mut cq, &mut cr);
                }
                mk.p.extend_from_slice(&[pp[0], pp[1], pp[2], q[0], q[1], q[2], r[0], r[1], r[2]]);
                mk.c.extend_from_slice(&[cp.r, cp.g, cp.b, cq.r, cq.g, cq.b, cr.r, cr.g, cr.b]);
                mk.sc.push(C.rubber.s);
                mk.ao.extend_from_slice(&[0.0, 0.0, 0.0]);
                mk.tris += 1;
            };
            tri(pa, pb, pc, c0, c0, c1);
            tri(pa, pc, pd, c0, c1, c1);
        }
    }
    cx.rect(&mut mk, -r_, r_, -w_ + 0.3, -w_ + 1.2, y1, C.white);
    cx.rect(&mut mk, -r_, r_, w_ - 1.2, w_ - 0.3, y1, C.white);
    let num_end = 6.0 + 150.0 * FT + 6.0 + 60.0 * FT + 12.0;
    let mut u = -r_ + num_end;
    while u + 36.6 < r_ - num_end {
        cx.rect(&mut mk, u, u + 36.6, -0.46, 0.46, y1, C.white);
        u += 61.0;
    }
    for en in &l.ends {
        let d = en.dir;
        let at = |s: f64| en.u + d * s;
        for i in 0..8 {
            for sd in [-1.0, 1.0] {
                let vc = sd * (2.75 + 0.88 + i as f64 * 3.5);
                cx.rect(
                    &mut mk,
                    m::min(at(6.0), at(6.0 + 45.7)),
                    m::max(at(6.0), at(6.0 + 45.7)),
                    vc - 0.88,
                    vc + 0.88,
                    y1,
                    C.white,
                );
            }
        }
        let s0 = 6.0 + 45.7 + 6.1;
        let txt = format!("{:02}", en.num);
        let rs = side_sign * d;
        for k in 0..2 {
            let dg = txt.as_bytes()[k] - b'0';
            let vc = rs * (if k == 0 { -1.0 } else { 1.0 }) * (6.1 / 2.0 + 2.3);
            for r in 0..5 {
                for c in 0..3 {
                    if !dig(dg as u32, r * 3 + c) {
                        continue;
                    }
                    let sa = s0 + (4 - r) as f64 * 3.66;
                    let vv = vc + rs * (c as f64 - 1.0) * 2.03;
                    cx.rect(
                        &mut mk,
                        m::min(at(sa), at(sa + 3.66)),
                        m::max(at(sa), at(sa + 3.66)),
                        vv - 1.015,
                        vv + 1.015,
                        y1,
                        C.white,
                    );
                }
            }
        }
        for sd in [-1.0, 1.0] {
            cx.rect(
                &mut mk,
                m::min(at(311.0), at(311.0 + 45.7)),
                m::max(at(311.0), at(311.0 + 45.7)),
                sd * 11.0 + if sd < 0.0 { -9.1 } else { 0.0 },
                sd * 11.0 + if sd > 0.0 { 9.1 } else { 0.0 },
                y1,
                C.white,
            );
        }
        for (ft, n) in [(500.0, 3), (1500.0, 3), (2000.0, 2), (2500.0, 2), (3000.0, 1)] {
            for sd in [-1.0, 1.0] {
                for i in 0..n {
                    let vin = 11.0 + i as f64 * (1.83 + 1.52);
                    cx.rect(
                        &mut mk,
                        m::min(at(ft * FT), at(ft * FT + 22.9)),
                        m::max(at(ft * FT), at(ft * FT + 22.9)),
                        if sd > 0.0 { vin } else { -vin - 1.83 },
                        if sd > 0.0 { vin + 1.83 } else { -vin },
                        y1,
                        C.white,
                    );
                }
            }
        }
        for k in 0..7 {
            let apex = en.u - d * (25.0 + k as f64 * 30.5);
            for sd in [-1.0, 1.0] {
                let len = m::min(w_ - 1.0, 40.0) * SQRT_2;
                let (du, dv) = (-d * FRAC_1_SQRT_2, sd * FRAC_1_SQRT_2);
                cx.strip(&mut mk, apex + du * len / 2.0, dv * len / 2.0, du, dv, len, 0.9, y1, C.yellow);
            }
        }
        cx.rect(&mut mk, m::min(en.u, en.u - d * 1.2), m::max(en.u, en.u - d * 1.2), -w_, w_, y1, C.yellow);
    }
    cx.rect(&mut mk, -r_ + 18.0 + t_, r_ - 18.0 - t_, tv - 0.15, tv + 0.15, y1, C.yellow);
    for &cu in &l.connectors {
        cx.rect(&mut mk, cu - 0.15, cu + 0.15, 0.0, tv, y1, C.yellow);
        let hv = 250.0 * FT;
        for i in 0..4 {
            let v0 = hv + (i as f64 - 2.0) * 0.61;
            let solid = i >= 2;
            if solid {
                cx.rect(&mut mk, cu - t_, cu + t_, v0, v0 + 0.305, y1, C.yellow);
            } else {
                let mut u = cu - t_;
                while u < cu + t_ - 0.5 {
                    cx.rect(&mut mk, u, m::min(u + 0.91, cu + t_), v0, v0 + 0.305, y1, C.yellow);
                    u += 1.83;
                }
            }
        }
    }
    cx.rect(&mut mk, ab::APRON_U0 + 20.0, ab::APRON_U1 - 20.0, 352.0, 352.3, y1, C.yellow);
    for s in AB_SLOTS.iter() {
        cx.rect(&mut mk, s.park.0 - 0.15, s.park.0 + 0.15, 352.0, s.park.1 - 14.0, y1, C.yellow);
        cx.rect(&mut mk, s.park.0 - 3.0, s.park.0 + 3.0, s.ramp.1 - 0.15 - 14.0, s.ramp.1 + 0.15 - 14.0, y1, C.yellow);
    }
    let mut u = ab::APRON_U0 + 60.0;
    while u < -820.0 {
        cx.rect(&mut mk, u - 0.15, u + 0.15, 370.0, 470.0, y1, C.yellow);
        u += 60.0;
    }

    // ---------------------------------------------------------------------------------------------- buildings
    let mut bg = Geo::new();
    bg.weather(e, 1.2, 0.28, 0.06);
    for b in AB_BUILDINGS.iter() {
        let c = cx.w(b.u, b.v, 0.0);
        bg.push(c[0], e, c[2], yaw_b, 0.0, 0.0, 1.0);
        building(&mut bg, b);
        bg.pop();
    }
    for [tu, tvv, tr, th] in AB_TANKS {
        let c = cx.w(tu, tvv, 0.0);
        bg.push(c[0], e, c[2], yaw_b, 0.0, 0.0, 1.0);
        tank(&mut bg, tr, th);
        bg.pop();
    }
    {
        let mut rr = Rng::new(1980.0);
        for u in [110.0, 140.0, 170.0] {
            let c = cx.w(u, 535.0, 0.0);
            bg.push(c[0], e, c[2], yaw_b, 0.0, 0.0, 1.0);
            revetment(&mut bg, 20.0, 24.0, 3.6);
            bg.pop();
        }
        let gd = AB_BUILDINGS.iter().find(|b| b.id == "guard").unwrap();
        let c = cx.w(gd.u, gd.v, 0.0);
        bg.push(c[0], e, c[2], yaw_b, 0.0, 0.0, 1.0);
        bag_wall(&mut bg, -5.2, -2.6, -5.2, 3.0, 1.2, &mut rr, 0.36);
        bag_wall(&mut bg, 5.2, 3.0, 5.2, -2.6, 1.2, &mut rr, 0.36);
        bag_wall(&mut bg, -5.2, 3.0, -2.2, 3.0, 1.2, &mut rr, 0.36);
        bag_wall(&mut bg, 2.2, 3.0, 5.2, 3.0, 1.2, &mut rr, 0.36);
        bg.pop();
    }
    {
        let c = cx.w(318.0, 620.0, 0.0);
        bg.push(c[0], e, c[2], yaw_b, 0.0, 0.0, 1.0);
        for [x, z, ww, dd] in
            [[0.0, -46.0, 90.0, 2.0], [0.0, 46.0, 90.0, 2.0], [-46.0, 0.0, 2.0, 90.0], [46.0, 0.0, 2.0, 90.0]]
        {
            bg.box_(x, 0.0, z, ww, 1.6, dd, C.earth, 1, None);
        }
        bg.pop();
    }

    // ---------------------------------------------------------------------------------------------- fixtures + lights
    let mut x = Geo::new();
    let mut lights: Vec<Light> = Vec::new();
    let lamp = |x: &mut Geo, lights: &mut Vec<Light>, u: f64, v: f64, c_hex: u32, h: f64| {
        let p = cx.w(u, v, 0.0);
        x.box_(p[0], e, p[2], 0.22, h, 0.22, C.lamp, 1, None);
        lights.push(([p[0], e + h + 0.08, p[2]], c_hex));
    };
    let mut u = -r_;
    while u <= r_ + 0.1 {
        for sd in [-1.0, 1.0] {
            lamp(&mut x, &mut lights, u, sd * (w_ + 1.5), if u.abs() > r_ - 610.0 { YEL } else { WHITE }, 0.4);
        }
        u += ab::EDGE_LT;
    }
    for en in &l.ends {
        let mut v = -w_ + 1.5;
        while v <= w_ - 1.5 {
            lamp(&mut x, &mut lights, en.u - en.dir * 1.0, v, GRN, 0.3);
            v += 3.05;
        }
        let mut v = -w_ + 3.0;
        while v <= w_ - 3.0 {
            lamp(&mut x, &mut lights, en.u - en.dir * 2.2, v, RED, 0.3);
            v += 9.1;
        }
        let mut k = 1;
        while k as f64 * 30.48 <= ab::ALS + 1.0 {
            let s = k as f64 * 30.48;
            let u = en.u - en.dir * s;
            let hgt = 0.6 + s * 0.004;
            let pc = cx.w(u, 0.0, 0.0);
            x.box_(pc[0], e, pc[2], 0.3, hgt, 0.3, C.lamp, 1, None);
            x.box_(pc[0], e + hgt, pc[2], 0.4, 0.2, 4.6, C.lamp, 1, None);
            for i in -2..=2 {
                lights.push((cx.w(u, i as f64 * 1.07, hgt + 0.3), WHITE));
            }
            if k == 10 {
                for sd in [-1.0, 1.0] {
                    for i in 0..8 {
                        lights.push((cx.w(u, sd * (4.0 + i as f64 * 1.52), hgt + 0.3), WHITE));
                    }
                }
            }
            if k <= 6 {
                for sd in [-1.0, 1.0] {
                    for i in 0..3 {
                        lights.push((cx.w(u, sd * (11.0 + i as f64 * 1.52), hgt + 0.3), RED));
                    }
                }
            }
            k += 1;
        }
        let lv = -side_sign * en.dir;
        for s in [152.0, 366.0] {
            for i in 0..3 {
                let p = cx.w(en.u + en.dir * s, lv * (w_ + 15.0 + i as f64 * 5.0), 0.0);
                x.box_(p[0], e, p[2], 1.4, 0.9, 1.4, C.metal_d, 1, None);
                lights.push(([p[0], e + 0.75, p[2]], if s < 200.0 { WHITE } else { RED }));
            }
        }
        {
            let p = cx.w(en.u + en.dir * 300.0, lv * (w_ + 60.0), 0.0);
            x.box_(p[0], e, p[2], 0.25, 6.0, 0.25, C.metal, 1, None);
            let q = cx.w(en.u + en.dir * 303.0, lv * (w_ + 60.0), 0.0);
            x.push(q[0], e + 5.7, q[2], yaw_b, 0.0, 0.0, 1.0);
            x.cyl(0.0, -0.45, 0.0, 0.45, 0.9, 6, C.orange, 0, 0.45, None);
            x.pop();
        }
        for k in 1..=11 {
            for sd in [-1.0, 1.0] {
                let u = en.u + en.dir * k as f64 * 304.8;
                let left = 12 - k;
                if left < 1 {
                    continue;
                }
                let p = cx.w(u, sd * (w_ + 20.0), 0.0);
                x.push(p[0], e, p[2], yaw_b, 0.0, 0.0, 1.0);
                x.box_(0.0, 0.4, 0.0, 3.4, 1.8, 0.4, C.sign, 1, None);
                x.box_(-1.2, 0.0, 0.0, 0.12, 0.4, 0.12, C.lamp, 1, None);
                x.box_(1.2, 0.0, 0.0, 0.12, 0.4, 0.12, C.lamp, 1, None);
                let txt = left.to_string();
                let tl = txt.len() as f64;
                for (q, ch) in txt.bytes().enumerate() {
                    let dg = (ch - b'0') as u32;
                    for r in 0..5 {
                        for c in 0..3 {
                            if dig(dg, r * 3 + c) {
                                for fz in [-0.21, 0.21] {
                                    x.box_(
                                        ((q as f64 - (tl - 1.0) / 2.0) * 1.0 + (c as f64 - 1.0) * 0.24)
                                            * if fz > 0.0 { 1.0 } else { -1.0 },
                                        0.55 + (4 - r) as f64 * 0.28,
                                        fz,
                                        0.22,
                                        0.26,
                                        0.02,
                                        C.white,
                                        1,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                }
                x.pop();
            }
        }
    }
    {
        let gse = surf(col(0xd8b84a, 1.0), SURF::METAL);
        let olive = col(0x5d6532, 1.0);
        let tyre = col(0x1c1c1e, 1.0);
        let red = C.red;
        let at = |x: &mut Geo, u: f64, v: f64, yaw_l: f64| {
            let p = cx.w(u, v, 0.0);
            x.push(p[0], e, p[2], yaw_b + yaw_l, 0.0, 0.0, 1.0);
        };
        let mut u = ab::APRON_U0 + 40.0;
        while u < ab::APRON_U1 {
            at(&mut x, u, ab::APRON_V1 - 4.0, 0.0);
            x.box_(0.0, 0.0, 0.0, 1.2, 0.6, 1.2, C.concrete, 1, None);
            x.box_(0.0, 0.6, 0.0, 0.45, 21.0, 0.45, C.metal, 1, None);
            x.box_(0.0, 21.4, -0.3, 4.2, 1.1, 1.0, C.metal_d, 1, None);
            for i in -1..=1 {
                let pp = x.at(i as f64 * 1.3, 21.6, -0.85);
                lights.push((pp, 0xfff0c8));
            }
            x.pop();
            u += 130.0;
        }
        let refueller = |x: &mut Geo| {
            x.box_(0.0, 0.5, -4.2, 2.5, 2.2, 2.2, olive, 1, None);
            x.box_(0.0, 0.5, 1.2, 2.5, 2.4, 8.2, olive, 1, None);
            x.box_(0.0, 2.9, 1.2, 0.6, 0.4, 0.6, C.metal, 1, None);
            for z in [-4.2, 0.5, 3.6] {
                for xx in [-1.25, 1.25] {
                    x.box_(xx, 0.0, z, 0.35, 1.0, 1.0, tyre, 1, None);
                }
            }
        };
        let tug = |x: &mut Geo| {
            x.box_(0.0, 0.35, 0.0, 1.9, 0.9, 3.2, gse, 1, None);
            x.box_(0.0, 1.25, 0.6, 1.6, 1.1, 1.2, gse, 1, None);
            for z in [-1.1, 1.1] {
                for xx in [-0.95, 0.95] {
                    x.box_(xx, 0.0, z, 0.3, 0.7, 0.7, tyre, 1, None);
                }
            }
        };
        let cart = |x: &mut Geo| {
            x.box_(0.0, 0.3, 0.0, 1.3, 1.1, 2.0, gse, 1, None);
            x.box_(0.0, 0.0, -1.4, 0.12, 0.3, 1.0, C.metal_d, 1, None);
            for z in [-0.7, 0.7] {
                for xx in [-0.7, 0.7] {
                    x.box_(xx, 0.0, z, 0.2, 0.5, 0.5, tyre, 1, None);
                }
            }
        };
        let crash = |x: &mut Geo| {
            x.box_(0.0, 0.6, 0.0, 2.9, 3.0, 9.5, red, 1, None);
            x.box_(0.0, 3.6, 2.0, 0.6, 0.6, 0.8, C.metal, 1, None);
            for z in [-3.3, 0.5, 3.0] {
                for xx in [-1.4, 1.4] {
                    x.box_(xx, 0.0, z, 0.4, 1.2, 1.2, tyre, 1, None);
                }
            }
        };
        type F<'a> = &'a dyn Fn(&mut Geo);
        let place: [(f64, f64, f64, F); 10] = [
            (-600.0, 470.0, 0.3, &refueller),
            (-560.0, 474.0, 0.3, &refueller),
            (230.0, 548.0, PI / 2.0, &refueller),
            (-722.0, 506.0, 0.0, &tug),
            (-505.0, 500.0, 0.4, &tug),
            (-470.0, 496.0, -0.2, &cart),
            (-748.0, 512.0, 0.2, &cart),
            (-640.0, 512.0, 1.2, &cart),
            (31.0, 532.0, 0.0, &crash),
            (48.0, 532.0, 0.0, &crash),
        ];
        for (u, v, yl, f) in place {
            at(&mut x, u, v, yl);
            f(&mut x);
            x.pop();
        }
    }
    let mut u = -r_ + 18.0;
    while u <= r_ - 18.0 {
        for sd in [-1.0, 1.0] {
            if !l.connectors.iter().any(|&cu| (cu - u).abs() < t_ + 10.0) {
                lamp(&mut x, &mut lights, u, tv + sd * (t_ + 1.2), BLU, 0.35);
            }
        }
        u += ab::EDGE_LT;
    }
    for &cu in &l.connectors {
        let mut v = w_ + 25.0;
        while v < tv - t_ - 10.0 {
            for sd in [-1.0, 1.0] {
                lamp(&mut x, &mut lights, cu + sd * (t_ + 1.2), v, BLU, 0.35);
            }
            v += 30.5;
        }
    }
    {
        let t = AB_BUILDINGS.iter().find(|b| b.id == "tower").unwrap();
        lights.push((cx.w(t.u, t.v, t.h + 2.0), 0x9dffb8));
    }
    for b in AB_BUILDINGS.iter() {
        if b.h > 11.0 {
            for su in [-1.0, 1.0] {
                lights.push((
                    cx.w(
                        b.u + su * (b.w / 2.0 - 0.6),
                        b.v + b.d / 2.0 - 0.6,
                        b.h + if b.typ == BuildingType::Dch { 6.0 } else { 0.4 },
                    ),
                    RED,
                ));
            }
        }
    }
    let fence_line = [
        [-ab::FENCE_U, ab::FENCE_V0],
        [ab::FENCE_U, ab::FENCE_V0],
        [ab::FENCE_U, ab::FENCE_V1],
        [-ab::FENCE_U, ab::FENCE_V1],
        [-ab::FENCE_U, ab::FENCE_V0],
    ];
    let mut panels = Geo::new();
    for i in 0..4 {
        let [u0, v0] = fence_line[i];
        let [u1, v1] = fence_line[i + 1];
        let len = m::hypot2(u1 - u0, v1 - v0);
        let n = (len / 3.05).ceil();
        let mut k = 0.0;
        while k <= n {
            let t = k / n;
            let pp = cx.w(u0 + (u1 - u0) * t, v0 + (v1 - v0) * t, 0.0);
            x.box_(pp[0], e, pp[2], 0.09, 2.75, 0.09, C.metal, 1, None);
            k += 1.0;
        }
        let mut k = 0.0;
        while k < n {
            let ta = k / n;
            let tb = m::min(1.0, (k + 4.0) / n);
            let (ua, va, ub, vb) = (u0 + (u1 - u0) * ta, v0 + (v1 - v0) * ta, u0 + (u1 - u0) * tb, v0 + (v1 - v0) * tb);
            if i == 2 && ((ua + ub) / 2.0 + 150.0).abs() < 12.0 {
                k += 4.0;
                continue;
            }
            let a = cx.w(ua, va, 0.05);
            let bp = cx.w(ub, vb, 0.05);
            let ct = cx.w(ub, vb, 2.45);
            let d = cx.w(ua, va, 2.45);
            panels.quad_w(a, bp, ct, d, C.metal);
            panels.quad_w(d, ct, bp, a, C.metal);
            for hh in [2.55, 2.68, 2.8] {
                let a2 = cx.w(ua, va, hh);
                let b2 = cx.w(ub, vb, hh);
                x.strut(a2, b2, 0.025, C.metal_d);
            }
            k += 4.0;
        }
    }
    AirbaseGeo {
        pavement: p.build(),
        markings: mk.build(),
        buildings: bg.build(),
        fixtures: x.build(),
        fence: panels.build(),
        lights,
    }
}

impl AirbaseGeo {
    /// The scene objects buildAirbase adds to its root ("airbase"), in order: airbase-pavement (ground material),
    /// airbase-markings (ground material, polygon offset -2 / -8), airbase-buildings, airbase-fixtures (drawn to
    /// 1,100 m: `rklod:0:1100`), airbase-fence (Lambert 0x8c9294, 32 % opacity, no depth write, both sides, no
    /// vertex colours, to 450 m), airbase-lights (an instanced sphere per lamp, unlit, colour per instance, sized up
    /// with distance: `ablamps`, to 2,600 m). Empty builds are left out, as the JS does.
    pub fn to_model(&self) -> Model {
        let mut md = Model::new();
        md.graph[md.root].name = "airbase".into();
        let gm = Material { key: "gm".into(), ..ground_material(false, false, None) };
        let mm =
            Material { key: "mm".into(), polygon_offset: Some((-2.0, -8.0)), ..ground_material(false, false, None) };
        let wm = |key: &str, lod_far: Option<f64>| {
            let mut m = world_material(&WorldMat::default());
            m.key = key.into();
            if let Some(f) = lod_far {
                m.patches.push(format!("rklod:0:{f}"));
                m.extra.push(("lodFar".into(), format!("{f}")));
            }
            m
        };
        let parts: [(&str, &GeoBuild, Material, &str); 4] = [
            ("airbase-pavement", &self.pavement, gm, "receive"),
            ("airbase-markings", &self.markings, mm, "receive"),
            ("airbase-buildings", &self.buildings, wm("buildings", None), ""),
            ("airbase-fixtures", &self.fixtures, wm("fixtures", Some(1100.0)), ""),
        ];
        for (name, d, mat, shadow) in parts {
            if d.tris == 0 {
                continue;
            }
            let mut mat = mat;
            if !shadow.is_empty() {
                mat.extra.push(("rkShadow".into(), shadow.into()));
            }
            let k = md.add_material(mat);
            let id = md.add_mesh(md.root, name, geo_from(d), &k);
            md.graph[id].matrix_auto_update = false;
        }
        if self.fence.tris > 0 {
            let fm = Material {
                key: "fence".into(),
                kind: MaterialKind::Lambert,
                color: Color::from_hex(0x8c9294 as f64),
                transparent: true,
                opacity: 0.32,
                depth_write: false,
                side: Side::Double,
                patches: vec!["lambert".into(), "rklod:0:450".into()],
                extra: vec![("lodFar".into(), "450".into()), ("rkShadow".into(), "none".into())],
                ..Material::default()
            };
            let k = md.add_material(fm);
            let mut g = geo_from(&self.fence);
            g.delete_attribute("color");
            let id = md.add_mesh(md.root, "airbase-fence", g, &k);
            md.graph[id].matrix_auto_update = false;
        }
        {
            let lm = Material {
                key: "lamps".into(),
                kind: MaterialKind::Basic,
                color: Color::from_hex(0xffffff as f64),
                tone_mapped: false,
                patches: vec!["ablamps".into(), "rklod:0:2600".into()],
                extra: vec![("lodFar".into(), "2600".into()), ("rkShadow".into(), "none".into())],
                ..Material::default()
            };
            let k = md.add_material(lm);
            let mut geo = sphere_geometry(0.16, 6.0, 4.0);
            geo.compute_bounding_sphere(); // (InstancedMesh.computeBoundingSphere computes the geometry's first)
            let id = md.add_mesh(md.root, "airbase-lights", geo, &k);
            md.scene.meshes.get_mut(&id).unwrap().eligible = false;
            let ms: Vec<Matrix4> = self
                .lights
                .iter()
                .map(|(p, _)| Matrix4::IDENTITY.set_position(Vector3::new(p[0], p[1], p[2])))
                .collect();
            let cs: Vec<Color> = self.lights.iter().map(|&(_, h)| Color::from_hex(h as f64)).collect();
            md.instances.push((id, ms));
            md.instance_colors.push((id, cs));
        }
        md
    }
}

// ---------------------------------------------------------------------------------------------------- buildings

fn building(g: &mut Geo, b: &Building) {
    match b.typ {
        BuildingType::Block => block_f(g, b),
        BuildingType::Fire => fire_f(g, b),
        BuildingType::Shed => shed_f(g, b),
        BuildingType::Tower => tower_f(g, b),
        BuildingType::Dch => dch(g, b),
        BuildingType::Barn => barn(g, b),
    }
}

/// `windowsX`: a window band on a face at local x = xf.
fn windows_x(g: &mut Geo, xf: f64, sx: f64, z0: f64, z1: f64, y0: f64, hh: f64, ww: f64, pitch: f64) {
    let mut z = z0 + pitch / 2.0;
    while z < z1 {
        g.box_(xf + sx * 0.04, y0, z, 0.08, hh, ww, C.glass, 1, None);
        z += pitch;
    }
}

/// `row(x0, x1, pitch, ww, y0, hh, skip)`: window holes along a face, skipping round a door.
fn row(x0: f64, x1: f64, pitch: f64, ww: f64, y0: f64, hh: f64, skip: Option<[f64; 2]>) -> Vec<Rect> {
    let mut out = Vec::new();
    let mut x = x0 + pitch / 2.0;
    while x < x1 {
        if let Some([sx, sw]) = skip
            && (x - sx).abs() < sw
        {
            x += pitch;
            continue;
        }
        out.push(Rect { x0: x - ww / 2.0, x1: x + ww / 2.0, y0, y1: y0 + hh });
        x += pitch;
    }
    out
}

/// A door of `faceF` (`{ x0, x1, h1, leaf, frame, kind, fan }`).
#[derive(Clone, Copy)]
struct FDoor {
    x0: f64,
    x1: f64,
    h1: f64,
    leaf: Option<Col>,
    frame: Option<Col>,
    kind: &'static str,
}

/// `faceF(g, w, H, zf, wins, doors, wallC, seed)`: one face, its windows (steel horizontal sliders) and doors.
fn face_f(g: &mut Geo, w: f64, hh: f64, zf: f64, wins: &[Rect], doors: &[FDoor], wall_c: Col, seed: f64) {
    let mut holes: Vec<Rect> =
        wins.iter().map(|h| Rect { x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: h.y0 + 0.008, y1: h.y1 - 0.008 }).collect();
    for d in doors {
        holes.push(Rect { x0: d.x0 + 0.008, x1: d.x1 - 0.008, y0: 0.25, y1: d.h1 - 0.008 });
    }
    wall_z(g, -w / 2.0, w / 2.0, 0.0, hh, zf, &holes, wall_c);
    for (k, h) in wins.iter().enumerate() {
        window_a(
            g,
            *h,
            zf,
            &WinOpts {
                wall: wall_c,
                frame: C.steel_w,
                style: "pict",
                bars: Some([2.0, 1.0]),
                sill: Some(C.concrete),
                head: None,
                head_h: 0.0,
                surround: None,
                seed: seed * 131.0 + k as f64,
            },
        );
    }
    for d in doors {
        arch::door_a(
            g,
            d.x0,
            d.x1,
            d.h1,
            zf,
            &DoorOpts {
                wall: wall_c,
                frame: Some(d.frame.unwrap_or(C.steel_w)),
                leaf: d.leaf.unwrap_or(C.metal_d),
                kind: if d.kind.is_empty() { "glazed" } else { d.kind },
                fan: 0.0,
                arch: None,
                step: false,
                hinge_r: false,
            },
        );
        box_a(g, d.x0 - 0.3, 0.0, zf, d.x1 + 0.3, 0.25, zf + 1.1, C.concrete, 1, None);
    }
}

/// `sidesF(g, b, H, fn)`: the four faces (0 front at -z, 1 back, 2 +x, 3 -x).
fn sides_f(g: &mut Geo, bw: f64, bd: f64, mut f: impl FnMut(&mut Geo, f64, f64, usize)) {
    for (side, yaw, fw, zf) in
        [(0, PI, bw, bd / 2.0), (1, 0.0, bw, bd / 2.0), (2, -PI / 2.0, bd, bw / 2.0), (3, PI / 2.0, bd, bw / 2.0)]
    {
        g.push(0.0, 0.0, 0.0, yaw, 0.0, 0.0, 1.0);
        f(g, fw, zf, side);
        g.pop();
    }
}

/// `dch(g, b)`: the double-cantilever maintenance hangar (the shop core's faces with real openings).
fn dch(g: &mut Geo, b: &Building) {
    let (hw, hd, bay) = (b.w / 2.0, b.d / 2.0, b.bay.unwrap());
    let core = b.d - 2.0 * bay;
    let (hh, dh) = (b.h, b.door.unwrap());
    let (zf, zb) = (-hd, hd);
    g.box_(0.0, 0.0, 0.0, b.w - 2.0, hh + 3.0, core, C.core, 1 | 4 | 8, None);
    for sz in [-1.0, 1.0] {
        let mut wins = row(-hw + 6.0, hw - 6.0, 4.2, 2.4, 3.0, 1.4, None);
        wins.extend(row(-hw + 6.0, hw - 6.0, 4.2, 2.4, 8.0, 1.4, None));
        let mut doors = Vec::new();
        let mut x = -hw + 20.0;
        while x < hw - 10.0 {
            doors.push(FDoor {
                x0: x - 1.5,
                x1: x + 1.5,
                h1: 3.2,
                leaf: Some(C.metal_d),
                frame: Some(C.metal_d),
                kind: "ledged",
            });
            x += 30.0;
        }
        g.push(0.0, 0.0, 0.0, if sz < 0.0 { PI } else { 0.0 }, 0.0, 0.0, 1.0);
        face_f(g, b.w - 2.0, hh + 3.0, core / 2.0, &wins, &doors, C.core, 7.0 + sz);
        g.pop();
    }
    g.gable(0.0, hh + 3.0, 0.0, b.w - 2.0, core, 2.2, C.roof_d, Some(C.core), 0.2);
    for sz in [-1.0, 1.0] {
        let zc = sz * (core / 2.0 + bay / 2.0);
        g.box_(0.0, dh + 0.4, zc, b.w, hh - dh - 0.4, bay, C.wall, 0, None);
        let mut x = -hw + 5.0;
        while x < hw {
            g.box_(x, dh - 0.6, zc, 0.5, 1.0, bay - 1.0, C.metal_d, 3, None);
            x += 10.0;
        }
        let mut x = -hw + 5.0;
        while x < hw {
            g.box_(x, dh - 0.35, zc, 0.6, 0.2, 0.6, C.lamp, 3, None);
            x += 10.0;
        }
        g.box_(0.0, dh, sz * hd - sz * 0.5, b.w, hh - dh + 0.6, 1.0, C.metal2, 1, None);
        let mut x = -hw + 5.0;
        while x < hw {
            g.box_(x, dh, sz * hd - sz * 1.05, 0.35, hh - dh + 0.6, 0.12, C.metal_d, 3, None);
            x += 10.0;
        }
    }
    for sx in [-1.0, 1.0] {
        g.box_(sx * (hw - 0.6), 0.0, 0.0, 1.2, hh + 0.6, b.d, C.wall, 1, None);
        windows_x(g, sx * hw, sx, -hd + 2.0, hd - 2.0, dh - 4.0, 2.5, 3.0, 6.0);
        windows_x(g, sx * hw, sx, -core / 2.0, core / 2.0, 2.5, 1.4, 1.6, 3.2);
    }
    let leaf = 35.0 * FT;
    let n = ((b.w - 2.0) / leaf).floor() as usize;
    for i in 0..n {
        let x = -hw + 1.0 + leaf / 2.0 + i as f64 * leaf;
        let odd = (i % 2) as f64;
        g.box_(x, 0.0, zb - 1.6 - odd * 0.5, leaf - 0.1, dh, 0.4, if i % 2 == 1 { C.metal } else { C.metal2 }, 1, None);
        let mut y = 2.0;
        while y < dh {
            g.box_(x, y, zb - 1.35 - odd * 0.5, leaf - 0.4, 0.08, 0.1, C.metal_d, 3, None);
            y += 2.4;
        }
    }
    for sx in [-1.0, 1.0] {
        for i in 0..3 {
            let x = sx * (hw - 1.2 - leaf / 2.0 - i as f64 * 0.15);
            g.box_(
                x,
                0.0,
                zf + 1.4 + i as f64 * 0.5,
                leaf - 0.1,
                dh,
                0.4,
                if i % 2 == 1 { C.metal } else { C.metal2 },
                1,
                None,
            );
        }
    }
    g.box_(0.0, 0.0, zf + 1.4, b.w - 2.0, 0.06, 1.6, C.metal_d, 1, None);
    let num = [1u32, 0, 2];
    for (q, &dg) in num.iter().enumerate() {
        for r in 0..5 {
            for c in 0..3 {
                if dig(dg, r * 3 + c) {
                    g.box_(
                        hw - 12.0 - q as f64 * 3.2 - (c as f64 - 1.0) * 0.8,
                        dh + 0.6 + (4 - r) as f64 * 0.7,
                        zf - 0.08,
                        0.75,
                        0.68,
                        0.1,
                        C.white,
                        1,
                        None,
                    );
                }
            }
        }
    }
}

/// `barn(g, b)`: the SR-71 shelter.
fn barn(g: &mut Geo, b: &Building) {
    let (hw, hd, dh) = (b.w / 2.0, b.d / 2.0, b.door.unwrap());
    let eave = dh + 1.6;
    g.box_(0.0, 0.0, hd - 0.3, b.w, eave, 0.6, C.corr, 1, None);
    for sx in [-1.0, 1.0] {
        g.box_(sx * (hw - 0.3), 0.0, 0.0, 0.6, eave, b.d, C.corr, 1, None);
    }
    g.box_(0.0, dh, -hd + 0.3, b.w, eave - dh, 0.6, C.corr, 1, None);
    g.gable(0.0, eave, 0.0, b.w, b.d, b.h - eave, C.roof_d, Some(C.corr), 0.4);
    g.box_(0.0, eave - 0.2, 0.0, b.w - 1.2, 0.2, b.d - 1.2, C.corr_d, 0, None);
    let mut z = -hd + 4.0;
    while z < hd {
        g.box_(0.0, eave - 1.0, z, b.w - 1.2, 0.8, 0.4, C.metal_d, 3, None);
        z += 7.0;
    }
    for sx in [-1.0, 1.0] {
        g.box_(sx * (hw - 5.5), 0.0, -hd - 0.4, 10.0, dh, 0.3, C.metal2, 1, None);
        g.box_(sx * (hw - 5.8), 0.0, -hd - 0.9, 10.0, dh, 0.3, C.metal, 1, None);
    }
    g.box_(-hw + 3.0, 0.0, -hd - 0.1, 1.8, 0.05, 0.1, C.yellow, 1, None);
}

/// `blockF(g, b)`: offices (base ops, squadron ops, the pump house, the guard house).
fn block_f(g: &mut Geo, b: &Building) {
    let fl = b.floors.map(|f| f as f64).filter(|&f| f != 0.0).unwrap_or(2.0);
    let fh = b.h / fl;
    let (hw, hd) = (b.w / 2.0, b.d / 2.0);
    let wh = m::min(1.5, fh - 1.4);
    let big = b.w > 10.0;
    g.box_(0.0, -0.3, 0.0, b.w + 0.2, 0.3, b.d + 0.2, C.conc2, 1, None);
    sides_f(g, b.w, b.d, |g, fw, zf, side| {
        let door = if side == 0 { Some(if big { [0.0, 2.2] } else { [0.0, 1.0] }) } else { None };
        let mut wins = Vec::new();
        let mut f = 0.0;
        while f < fl {
            let skip = if f == 0.0 { door.map(|d| [d[0], d[1] + 1.2]) } else { None };
            wins.extend(row(-fw / 2.0 + 1.0, fw / 2.0 - 1.0, 3.4, 1.8, f * fh + 1.0, wh, skip));
            f += 1.0;
        }
        let doors: Vec<FDoor> = match door {
            Some(d) => vec![FDoor {
                x0: d[0] - d[1] / 2.0,
                x1: d[0] + d[1] / 2.0,
                h1: 2.4,
                leaf: Some(if big { C.glass_l } else { C.metal_d }),
                frame: Some(C.steel_w),
                kind: if big { "glazed" } else { "panel" },
            }],
            None => Vec::new(),
        };
        let w_used: &[Rect] = if side < 2 || fw > 6.0 { &wins } else { &[] };
        face_f(g, fw, b.h, zf, w_used, &doors, C.wall2, b.u + side as f64);
    });
    g.box_(0.0, b.h, 0.0, b.w + 0.3, 0.6, b.d + 0.3, C.concrete, 0, None);
    g.box_(0.0, b.h + 0.6, 0.0, b.w - 0.6, 0.06, b.d - 0.6, C.roof_d, 1, None);
    if big {
        g.box_(0.0, 2.8, -hd - 1.6, 6.0, 0.25, 3.2, C.concrete, 1, None);
        for sx in [-1.0, 1.0] {
            g.box_(sx * 2.6, 0.25, -hd - 2.9, 0.16, 2.55, 0.16, C.steel_w, 1, None);
        }
    }
    let mut x = -hw + 4.0;
    while x < hw - 2.0 {
        g.box_(x, b.h + 0.6, 2.0, 1.8, 1.0, 1.2, C.metal, 1, None);
        x += 9.0;
    }
    if b.id == "guard" {
        g.box_(0.0, 3.5, -hd - 0.2, 0.6, 1.2, 0.2, C.sign, 1, None);
        g.box_(0.0, 2.0, -hd - 0.9, 0.12, 1.5, 0.12, C.metal, 1, None);
    }
}

/// `fireF(g, b)`: the fire station.
fn fire_f(g: &mut Geo, b: &Building) {
    let (hw, hd) = (b.w / 2.0, b.d / 2.0);
    g.box_(0.0, -0.3, 0.0, b.w + 0.2, 0.3, b.d + 0.2, C.conc2, 1, None);
    sides_f(g, b.w, b.d, |g, fw, zf, side| {
        if side == 0 {
            let bays: Vec<Rect> = (0..4)
                .map(|i| {
                    let x = -hw + 5.0 + i as f64 * 8.5;
                    Rect { x0: x - 3.1, x1: x + 3.1, y0: 0.0, y1: 5.2 }
                })
                .collect();
            let holes: Vec<Rect> =
                bays.iter().map(|h| Rect { x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: -0.3, y1: h.y1 - 0.008 }).collect();
            wall_z(g, -fw / 2.0, fw / 2.0, 0.0, b.h, zf, &holes, C.wall2);
            for h in &bays {
                reveal(
                    g,
                    Rect { x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: -0.3, y1: h.y1 - 0.008 },
                    zf,
                    zf - 0.4,
                    C.wall2,
                    false,
                );
                let mut y = 0.0;
                while y < h.y1 - 0.05 {
                    let c = if m::round(y / 0.33) % 2.0 != 0.0 { C.red } else { shade(C.red, 0.9) };
                    box_a(g, h.x0 + 0.04, y, zf - 0.42, h.x1 - 0.04, y + 0.3, zf - 0.37, c, 0, None);
                    y += 0.33;
                }
                box_a(g, h.x0 - 0.1, h.y1 - 0.05, zf - 0.6, h.x1 + 0.1, h.y1 + 0.3, zf - 0.37, C.metal_d, 0, None);
                box_a(g, h.x0 - 0.05, -0.02, zf - 0.45, h.x1 + 0.05, 0.03, zf + 0.05, C.metal_d, 0, None);
            }
        } else if side == 1 {
            face_f(
                g,
                fw,
                b.h,
                zf,
                &row(-fw / 2.0 + 1.0, fw / 2.0 - 1.0, 3.2, 1.6, 1.2, 1.3, None),
                &[FDoor { x0: -0.5, x1: 0.5, h1: 2.3, leaf: None, frame: None, kind: "panel" }],
                C.wall2,
                41.0,
            );
        } else {
            face_f(
                g,
                fw,
                b.h,
                zf,
                &row(-fw / 2.0 + 1.0, fw / 2.0 - 1.0, 3.6, 1.6, 1.2, 1.3, None),
                &[],
                C.wall2,
                42.0 + side as f64,
            );
        }
    });
    g.box_(0.0, b.h, 0.0, b.w + 0.3, 0.5, b.d + 0.3, C.concrete, 0, None);
    g.box_(hw - 3.0, b.h + 0.5, hd - 3.0, 3.0, 6.0, 3.0, C.wall2, 1, None);
    g.box_(hw - 3.0, b.h + 6.5, hd - 3.0, 3.4, 0.3, 3.4, C.concrete, 0, None);
    let mut y = 1.0;
    while y < 5.5 {
        g.box_(hw - 3.0, b.h + 0.5 + y, hd - 4.52, 0.8, 0.9, 0.06, C.glass, 1, None);
        y += 1.5;
    }
}

/// `shedF(g, b)`: supply / shops, corrugated steel on a block dado.
fn shed_f(g: &mut Geo, b: &Building) {
    let (hw, hd) = (b.w / 2.0, b.d / 2.0);
    g.box_(0.0, -0.3, 0.0, b.w + 0.2, 0.3, b.d + 0.2, C.conc2, 1, None);
    sides_f(g, b.w, b.d, |g, fw, zf, side| {
        // doors: x0, x1, y1
        let mut doors: Vec<[f64; 3]> = Vec::new();
        if side == 0 {
            for i in 0..3 {
                let c = -hw + 10.0 + i as f64 * (b.w - 20.0) / 2.0;
                doors.push([c - 2.5, c + 2.5, 4.5]);
            }
        }
        let wins = row(-fw / 2.0 + 2.0, fw / 2.0 - 2.0, 5.0, 2.4, 5.6, 1.0, None);
        let mut holes: Vec<Rect> = wins
            .iter()
            .map(|h| Rect { x0: h.x0 + 0.008, x1: h.x1 - 0.008, y0: h.y0 + 0.008, y1: h.y1 - 0.008 })
            .collect();
        holes.extend(doors.iter().map(|d| Rect { x0: d[0] + 0.008, x1: d[1] - 0.008, y0: -0.3, y1: d[2] - 0.008 }));
        wall_z(g, -fw / 2.0, fw / 2.0, 0.0, b.h, zf, &holes, C.corr);
        {
            let mut x = -fw / 2.0;
            let mut all = doors.clone();
            all.push([fw / 2.0, fw / 2.0, 0.0]);
            for d in all {
                if d[0] - 0.3 > x + 0.1 {
                    box_a(g, x, 0.0, zf - 0.04, d[0] - 0.3, 1.2, zf + 0.02, C.wall2, 1 | 4, None);
                }
                x = d[1] + 0.3;
            }
        }
        for (k, h) in wins.iter().enumerate() {
            window_a(
                g,
                *h,
                zf,
                &WinOpts {
                    wall: C.corr_d,
                    frame: C.steel_w,
                    style: "pict",
                    bars: Some([3.0, 1.0]),
                    sill: Some(C.concrete),
                    head: None,
                    head_h: 0.0,
                    surround: None,
                    seed: b.u + k as f64,
                },
            );
        }
        for d in &doors {
            reveal(
                g,
                Rect { x0: d[0] + 0.008, x1: d[1] - 0.008, y0: -0.3, y1: d[2] - 0.008 },
                zf,
                zf - 0.32,
                C.corr_d,
                false,
            );
            box_a(g, d[0] + 0.05, -0.25, zf - 0.34, d[1] - 0.05, d[2] - 0.1, zf - 0.28, C.metal2, 0, None);
            box_a(g, d[0] + 0.1, 0.9, zf - 0.28, d[1] - 0.1, 1.0, zf - 0.25, C.metal_d, 0, None);
            box_a(g, d[0] - 0.6, d[2] - 0.05, zf - 0.05, d[1] + 0.6, d[2] + 0.12, zf + 0.12, C.metal_d, 0, None);
        }
    });
    g.gable(0.0, b.h, 0.0, b.w, b.d, 2.4, C.roof_d, Some(C.corr), 0.5);
    g.box_(0.0, b.h - 0.08, 0.0, b.w + 1.0, 0.16, b.d + 1.0, C.metal_d, 1 | 2, None);
    g.box_(0.0, 0.0, -hd - 3.0, b.w * 0.6, 1.2, 6.0, C.concrete, 1, None);
    let mut x = -hw + 8.0;
    while x < hw - 4.0 {
        g.box_(x, b.h + 2.3, 0.0, 0.6, 0.5, 0.6, C.metal_d, 1, None);
        x += 12.0;
    }
}

/// `towerF(g, b)`: the control tower.
fn tower_f(g: &mut Geo, _b: &Building) {
    let hh = 27.0;
    g.box_(0.0, -0.3, 0.0, 9.0, 0.3, 9.0, C.conc2, 1, None);
    sides_f(g, 7.0, 7.0, |g, fw, zf, side| {
        let mut wins = Vec::new();
        let mut y = 3.0;
        while y < hh - 2.0 {
            if side != 3 {
                wins.push(Rect { x0: -0.8, x1: 0.8, y0: y, y1: y + 1.4 });
            }
            y += 3.4;
        }
        let doors = if side == 0 {
            vec![FDoor { x0: -0.55, x1: 0.55, h1: 2.2, leaf: Some(C.metal_d), frame: None, kind: "panel" }]
        } else {
            Vec::new()
        };
        face_f(g, fw, hh, zf, &wins, &doors, C.concrete, 50.0 + side as f64);
    });
    let mut y = 2.8;
    while y < hh - 1.0 {
        g.box_(0.0, y - 0.05, 0.0, 7.12, 0.12, 7.12, C.conc2, 0, None);
        y += 3.4;
    }
    g.box_(0.0, hh, 0.0, 11.5, 0.4, 11.5, C.conc2, 0, None);
    for s in [-1.0, 1.0] {
        g.box_(s * 5.7, hh + 0.4, 0.0, 0.08, 1.0, 11.5, C.metal, 3, None);
        g.box_(0.0, hh + 0.4, s * 5.7, 11.5, 1.0, 0.08, C.metal, 3, None);
    }
    for s in [-1.0, 1.0] {
        for k in -2..=2 {
            let kf = k as f64;
            g.box_(s * 5.7, hh + 0.4, kf * 2.6, 0.06, 1.0, 0.06, C.metal, 3, None);
            g.box_(kf * 2.6, hh + 0.4, s * 5.7, 0.06, 1.0, 0.06, C.metal, 3, None);
        }
    }
    g.box_(0.0, hh + 0.4, 0.0, 9.4, 0.9, 9.4, C.concrete, 1, None);
    let (y0, ch, r0, r1) = (hh + 1.3, 3.4, 4.7, 5.2);
    for i in 0..4 {
        g.push(0.0, 0.0, 0.0, i as f64 * PI / 2.0, 0.0, 0.0, 1.0);
        g.quad([-r0, y0, -r0], [r0, y0, -r0], [r1, y0 + ch, -r1], [-r1, y0 + ch, -r1], C.glass_l);
        for k in -2..=2 {
            let kf = k as f64;
            g.strut([kf * r0 / 2.5, y0, -r0 - 0.02], [kf * r1 / 2.5, y0 + ch, -r1 - 0.02], 0.12, C.frame);
        }
        g.strut([-r0, y0 + ch * 0.55, -r0 - 0.3], [r0, y0 + ch * 0.55, -r0 - 0.3], 0.08, C.frame);
        g.pop();
    }
    g.box_(0.0, y0, 0.0, 9.2, 0.6, 9.2, C.frame, 2, None);
    g.box_(0.0, y0 + ch, 0.0, 11.6, 0.5, 11.6, C.conc2, 1, None);
    g.box_(0.0, y0 + ch + 0.5, 0.0, 10.8, 0.3, 10.8, C.metal_d, 1, None);
    g.box_(0.0, y0 + ch + 0.8, 0.0, 0.3, 1.6, 0.3, C.metal, 1, None);
    for i in 0..3 {
        g.box_(4.2, y0 + ch + 0.5, -3.0 + i as f64 * 3.0, 0.1, 2.2, 0.1, C.metal, 3, None);
    }
    g.box_(3.6, 0.0, -3.6, 1.2, hh, 1.2, C.conc2, 1, None);
}

/// `revetment(g, wi, de, hh)`: an earth-filled corrugated-steel bin revetment, open to -z.
fn revetment(g: &mut Geo, wi: f64, de: f64, hh: f64) {
    let t = 1.2;
    let hw = wi / 2.0;
    g.box_(0.0, 0.0, de / 2.0 - t / 2.0, wi + 2.0 * t, hh, t, C.corr_d, 1, Some(C.earth));
    for s in [-1.0, 1.0] {
        g.box_(s * (hw + t / 2.0), 0.0, 0.0, t, hh, de, C.corr_d, 1, Some(C.earth));
        g.box_(s * (hw + t / 2.0), 0.0, -de / 2.0 + 0.05, t + 0.1, hh + 0.1, 0.12, C.metal_d, 1, None);
    }
    for s in [-1.0, 1.0] {
        let mut z = -de / 2.0 + 2.0;
        while z < de / 2.0 - t {
            g.box_(s * (hw - 0.04), 0.0, z, 0.08, hh, 0.14, C.metal_d, 1, None);
            g.box_(s * (hw + t + 0.04), 0.0, z, 0.08, hh, 0.14, C.metal_d, 1, None);
            z += 3.0;
        }
    }
    g.box_(0.0, 0.02, 0.0, wi, 0.04, de, C.ramp, 1, None);
}

/// `tank(g, r, h)`: a fuel farm tank with its stair.
fn tank(g: &mut Geo, r: f64, h: f64) {
    g.cyl(0.0, 0.0, 0.0, r, h, 20, C.tank, 0, r, None);
    g.cyl(0.0, h, 0.0, r, 1.6, 20, shade(C.tank, 0.92), 0, 0.6, None);
    g.strut([r * 0.92, 0.0, 0.6], [r * 0.18, h + 1.3, 0.6], 0.25, C.metal_d);
    g.cyl(0.0, 0.0, 0.0, r + 0.25, 0.5, 20, C.concrete, 0, r + 0.25, None);
}

/// The lamps' colours as three stores them (`setColorAt(i, color.setHex(hex))`: linear).
pub fn lamp_colour(hex: u32) -> Color {
    Color::from_hex(hex as f64)
}
