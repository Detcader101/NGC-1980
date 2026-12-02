//! `game/js/units/air/rotary/ch46model.js`: the CH-46E Sea Knight exterior as data. Tandem rotors on their pylons
//! (articulated 3-blade heads whose blades flap into the tip-path plane, blur discs), the T58 nacelles, sponsons with
//! the main gear, twin nose wheels, the rear ramp and its struts, the crew door, glazing, the two pilots and the crew
//! chief as the JS's own boxes (not figures.js), the two door guns with their gunners, lights, the 1980 USMC markings.
//! The airframe is drawn to NADC-81118-60 fig. 2-1 ([`crate::ch46trace`]): the shape is the JS's, not re-fitted.
//!
//! Levels (renderkit/lod.js): every mesh but the far one dissolves out by 700 m (`detail`), the far level (a coarse
//! fuselage, pylons and sponsons in one draw) takes over past 700 m (`createLOD`).

use crate::ch46trace;
use crate::lod::{self, LodEntry};
use crate::meshkit::{self as k, CanvasTex};
use crate::rotarykit::{
    BOpts, Bucket, b_mat, box_g, canvas, clamp, cyl_x, cyl_y, cyl_z, decal, flash_mesh, full, glass, group, loft,
    m_mat, merge, qh, ring_geo, rod_g, rot, rr, set_rot, shift, side_decal, slab3, smooth, sph, sph_g, text_recipe,
};
use ngc_core::jsmath as m;
use ngc_core::jsutil::to_fixed_num;
use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::gamemats::{DetailSpec, Opts, Rk};
use ngc_geo::loftkit::{Sampler, pl, sampler};
use ngc_geo::primitives::{SphereParams, circle_geometry, sphere_geometry_with};
use ngc_geo::{BufferGeometry, Model, Side};
use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

/// `CH46M`
pub mod ch46m {
    use super::{D2R, PI};
    pub const GROUND: f64 = -1.80;
    pub const R: f64 = 7.77;
    pub const OMEGA: f64 = 264.0 * PI / 30.0;
    pub const TILT: f64 = 4.5 * D2R;
    pub const TILT_F: f64 = 6.1 * D2R;
    pub const TILT_A: f64 = 3.6 * D2R;
    pub const HUB_F: [f64; 3] = [0.0, 2.53, -5.03];
    pub const HUB_A: [f64; 3] = [0.0, 3.33, 5.03];
    pub const NOSE_WHEEL: f64 = -5.08;
    pub const MAIN_WHEEL: [f64; 2] = [1.89, 2.43];
    pub const RAMP_HINGE: [f64; 3] = [0.0, -1.12, 3.55];
    pub const RAMP_LEN: f64 = 3.77;
    pub const RAMP_UP: f64 = 0.477;
    pub const RAMP_DOWN: f64 = -0.18;
}
use ch46m as C;

const LV: [f64; 3] = [0.55, 0.15, -0.25];
const Z0: f64 = -6.84;
const Z1: f64 = 7.0;

/// `roofY`: the cabin roof (the drawn roof line under the pylons)
pub fn roof_y(z: f64) -> f64 {
    pl(&[[-6.0, 1.11], [-5.5, 1.36], [-1.6, 1.38], [2.1, 1.20], [4.5, 1.15], [6.95, 1.10]], z)
}

struct Tr {
    s_top: Sampler,
    s_bot: Sampler,
    t_hw: Sampler,
}
impl Tr {
    fn new() -> Self {
        Tr {
            s_top: sampler(&ch46trace::side_cols(true), 0.12, None),
            s_bot: sampler(&ch46trace::side_cols(false), 0.15, None),
            t_hw: sampler(&ch46trace::top_cols(), 0.12, None),
        }
    }
    fn top(&self, z: f64) -> f64 {
        self.s_top.at(z).unwrap()
    }
    fn bot(&self, z: f64) -> f64 {
        self.s_bot.at(z).unwrap()
    }
    fn cab_top(&self, z: f64) -> f64 {
        if z < -6.0 {
            m::min(self.top(z), roof_y(-6.0) + (z + 6.0) * 0.9)
        } else if z > 6.6 {
            roof_y(z) - (z - 6.6) * 1.2
        } else {
            roof_y(z)
        }
    }
    fn cab_w(&self, z: f64) -> f64 {
        m::min(1.12, if z > 0.6 && z < 2.8 { 1.12 } else { self.t_hw.at(z).unwrap() })
    }
}

/// `FUS`: the fuselage stations [z, top, bottom, half width, top corner r, bottom corner r]
fn fus(tr: &Tr) -> Vec<[f64; 6]> {
    let mut fzs = Vec::new();
    let mut z = Z0;
    while z < Z1 - 1e-6 {
        fzs.push(to_fixed_num(z, 3));
        z += if z < -5.5 {
            0.06
        } else if z > 6.0 {
            0.1
        } else {
            0.2
        };
    }
    fzs.push(Z1);
    fzs.iter()
        .enumerate()
        .map(|(i, &z)| {
            let t = tr.cab_top(z);
            let b = m::min(t - 0.05, tr.bot(z));
            let w = m::max(0.06, if i == 0 { 0.06 } else { tr.cab_w(z) });
            let hgt = t - b;
            let nose = if z < -5.2 { m::min(1.0, (-5.2 - z) / 1.2) } else { 0.0 };
            [
                z,
                t,
                b,
                w,
                m::min(m::min(0.42 + 0.4 * nose, w * (0.5 + 0.35 * nose)), hgt * (0.35 + 0.12 * nose)),
                m::min(m::min(0.22 + 0.3 * nose, w * (0.4 + 0.3 * nose)), hgt * (0.25 + 0.15 * nose)),
            ]
        })
        .collect()
}

/// `skinMat(z0, z1, qh, s)`: 0 green, 1 glass, 2 anti-glare black, 3 lighter green (access panels), -1 a hole
fn skin_mat(z0: f64, z1: f64, qh: usize, s: f64) -> i32 {
    if z0 >= -6.70 && z1 <= -6.55 && qh <= 3 {
        return 2;
    }
    if z0 >= -6.70 && z1 <= -5.42 && (2..=6).contains(&qh) {
        return 1;
    }
    if z0 >= -6.55 && z1 <= -5.82 && qh <= 1 {
        return 1;
    }
    if z0 >= -5.82 && z1 <= -5.0 && qh <= 1 {
        return 1;
    }
    if z0 >= -6.70 && z1 <= -6.30 && (8..=10).contains(&qh) {
        return 1;
    }
    if s > 0.0 && z0 >= -4.6 && z1 <= -3.8 && (5..=11).contains(&qh) {
        return -1;
    }
    if z0 >= 3.9 && qh >= 11 {
        return -1;
    }
    if z0 >= -1.2 && z1 <= 1.2 && (qh == 3 || qh == 4) {
        return 3;
    }
    0
}

/// `buildCH46Mesh(o)`'s options: the modex (`o.modex ?? 5`) and the BuNo (`o.buno ?? '154038'`).
#[derive(Clone, Debug)]
pub struct Ch46Opts {
    pub modex: u32,
    pub buno: String,
}
impl Default for Ch46Opts {
    fn default() -> Self {
        Ch46Opts { modex: 5, buno: "154038".to_string() }
    }
}

/// One blade's hinges (`{ flap, pitch, a0 }`).
#[derive(Clone, Copy, Debug)]
pub struct Blade {
    pub flap: ObjId,
    pub pitch: ObjId,
    pub a0: f64,
}

/// A rotor (`parts.rotors[i]`): the mast, the spinning hub, the blades, the blur disc and its two materials, the
/// phase.
#[derive(Clone, Debug)]
pub struct Rotor {
    pub mast: ObjId,
    pub spin: ObjId,
    pub bl: [Blade; 3],
    pub dir: f64,
    pub disc_g: ObjId,
    pub dm: String,
    pub tm: String,
    pub psi: f64,
}

/// A door gun (`parts.guns[i]`): the yaw and pitch groups, the muzzle flash, the gunner, the side, the rest yaw and
/// the current yaw / pitch.
#[derive(Clone, Debug)]
pub struct DoorGun {
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub fl: ObjId,
    pub gn: ObjId,
    pub s: f64,
    pub y0: f64,
    pub cy: f64,
    pub cp: f64,
}

/// What `animate(S, dt, time)` reads (`S = {}`: every field absent).
#[derive(Clone, Debug, Default)]
pub struct Ch46Look {
    /// `S.nr`: rotor speed over the nominal (0..1; `ngc_sim::RotaryView::rotor / CH46M.OMEGA`)
    pub nr: Option<f64>,
    /// `S.cone`: coning (rad)
    pub cone: Option<f64>,
    /// `S.coll`: collective (0..1)
    pub coll: Option<f64>,
    /// `S.F`, `S.A`: the front and aft tip-path plane tilts (tx, ty)
    pub f: Option<(f64, f64)>,
    pub a: Option<(f64, f64)>,
    /// `S.ramp`: 0 up .. 1 down
    pub ramp: Option<f64>,
    pub run: bool,
    pub light: bool,
    /// `S.n1`: the engines' gas generator speed (0..1)
    pub n1: Option<f64>,
    /// `S.gunAim`: where the door guns aim (world direction)
    pub gun_aim: Option<Vector3>,
    pub gun_firing: bool,
}

/// `buildCH46Mesh()`'s result: the model and its handles.
pub struct Ch46 {
    pub model: Model,
    pub ramp: ObjId,
    pub chief: ObjId,
    pub rotors: [Rotor; 2],
    pub guns: [DoorGun; 2],
    /// the cockpit's crew, seats and panel (the player's cockpit takes their place)
    pub cockpit_bits: Vec<ObjId>,
    pub struts: [(ObjId, f64); 2],
    pub beacons: [ObjId; 2],
    pub navs: [(ObjId, String); 3],
    /// the exhaust glows' materials
    pub heat: [String; 2],
    pub engines: [ObjId; 2],
    pub glass_m: String,
    pub lens_m: String,
    pub beacon_m: String,
    pub beacon_off: String,
    pub nav_off: String,
    /// the levels: `skinLOD0` (empty: every near part is a `detail`), `skinLOD2` (the far body)
    pub near: ObjId,
    pub far: ObjId,
    pub lods: Vec<LodEntry>,
    /// the lowered ramp's lip (where the squad steps off), local
    pub ramp_end: Vector3,
    /// `GUNS`: the door guns' places (the yaw groups' positions)
    pub gun_pos: [Vector3; 2],
    pub canvases: Vec<CanvasTex>,
}

fn opt_role(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}
fn shin(s: f64) -> Opts<'static> {
    Opts { shininess: Some(s), ..Opts::default() }
}

/// `buildCH46Mesh(o)`. `random` is the game's `Math.random` (the rotors' start phase: two draws).
pub fn build_ch46_mesh(o: &Ch46Opts, random: &mut dyn FnMut() -> f64) -> Ch46 {
    let tr = Tr::new();
    let fus = fus(&tr);
    let fz: Vec<f64> = fus.iter().map(|f| f[0]).collect();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "ch46".into();
    let flat_d = Opts { rk: Rk::Spec { role: Some("flat"), detail: DetailSpec::Base }, ..Opts::default() };
    let green_m = m_mat(&mut md, 0x5c6a45, &flat_d);
    let green2_m = m_mat(&mut md, 0x66744d, &flat_d);
    let dark_m = m_mat(&mut md, 0x2c3226, &Opts::default());
    let black_m = m_mat(&mut md, 0x141512, &Opts { shininess: Some(6.0), ..opt_role("dark") });
    let metal_m = m_mat(&mut md, 0x4a4d4f, &shin(50.0));
    let blade_m = m_mat(&mut md, 0x1d1f1d, &shin(25.0));
    let tip_m = m_mat(&mut md, 0xe2bb1a, &Opts::default());
    let _red_m = m_mat(&mut md, 0xa8231b, &Opts::default());
    let soot_m = m_mat(&mut md, 0x2a2622, &shin(4.0));
    let tyre_m = m_mat(&mut md, 0x161616, &shin(4.0));
    let hub_m = m_mat(&mut md, 0x5a5d58, &shin(40.0));
    let glass_m = glass(&mut md, 0x86a5a0, 0.32);
    let win_m = m_mat(&mut md, 0x1b2622, &Opts { shininess: Some(90.0), ..opt_role("lamp") });
    let inner_m = m_mat(&mut md, 0x30362a, &Opts { side: Some(Side::Back), ..opt_role("flat") });
    let seat_m = m_mat(&mut md, 0x9a2a1c, &opt_role("fabric"));
    let floor_m = m_mat(&mut md, 0x2a2d27, &opt_role("rubber"));
    let suit = m_mat(&mut md, 0x56603f, &opt_role("fabric"));
    let vest = m_mat(&mut md, 0x394030, &opt_role("fabric"));
    let helmet = m_mat(&mut md, 0x3f4a2c, &opt_role("flat"));
    let skin = m_mat(&mut md, 0xc19a77, &opt_role("skin"));
    let visor = m_mat(&mut md, 0x151515, &opt_role("lamp"));
    let mut body = Bucket::new();

    // ---- fuselage: outer skin (two half lofts in one: the door is on the right only) + inner lining
    let rings: Vec<Vec<[f64; 3]>> =
        fus.iter().map(|&[z, t, b, w, rt, rb]| full(&rr(z, t, b, w, rt, rb, &LV))).collect();
    let skin_fn = |r: usize, kk: usize| skin_mat(fz[r], fz[r + 1], qh(kk), if kk < 13 { 1.0 } else { -1.0 });
    k::mesh_multi(&mut md, loft(&rings, skin_fn, 0, 0), &[&green_m, &glass_m, &black_m, &green2_m], g, "fuselage");
    let coarse: Vec<Vec<[f64; 3]>> =
        rings.iter().enumerate().filter(|(i, _)| i % 4 == 0 || *i == rings.len() - 1).map(|(_, r)| r.clone()).collect();
    let mut far_parts: Vec<BufferGeometry> = vec![loft(&coarse, |_, _| 0, 0, 0)];
    let lining = loft(
        &rings[1..],
        |r, kk| {
            let mm = skin_mat(fz[r + 1], fz[r + 2], qh(kk), if kk < 13 { 1.0 } else { -1.0 });
            if mm == 1 { -1 } else { 0 }
        },
        -1,
        -1,
    );
    k::mesh(&mut md, lining, &inner_m, g, "lining");
    body.add(box_g(2.1, 0.05, 7.85, 0.0, -0.95, -0.375), &floor_m);
    for s in [-1.0, 1.0] {
        body.add(box_g(0.42, 0.06, 7.6, s * 0.86, -0.52, -0.2), &seat_m);
        body.add(box_g(0.06, 0.5, 7.6, s * 1.05, -0.24, -0.2), &seat_m);
        let mut z = -3.6;
        while z <= 3.6 {
            body.add(rod_g([s * 0.68, -0.95, z], [s * 0.68, -0.52, z], 0.03, 4.0), &metal_m);
            z += 0.9;
        }
    }
    body.add(box_g(2.0, 1.9, 0.06, 0.0, 0.0, -5.0), &dark_m);

    // ---- cabin windows, the escape hatch, crew door frame, hoist, steps
    for s in [-1.0, 1.0] {
        for (z, y, hatch) in [(-2.38, 0.23, false), (-0.84, 0.08, true), (0.03, 0.05, false), (1.54, -0.05, false)] {
            let mut w = cyl_x(0.215, 0.03, 16.0);
            w.translate(s * 1.127, y, z);
            body.add(w, &win_m);
            let mut r = cyl_x(0.25, 0.022, 16.0);
            r.translate(s * 1.12, y, z);
            body.add(r, &dark_m);
            if hatch {
                body.add(box_g(0.02, 0.62, 0.62, s * 1.115, y, z), &green2_m);
            }
        }
    }
    body.add(box_g(0.05, 0.06, 0.92, 1.12, 0.62, -4.2), &dark_m);
    body.add(box_g(0.05, 1.7, 0.06, 1.12, -0.2, -4.62), &dark_m);
    body.add(box_g(0.05, 1.7, 0.06, 1.12, -0.2, -3.78), &dark_m);
    {
        let up = group(&mut md, g, "doorUpper", 1.13, 0.62, -4.2);
        rot(&mut md, up, |e| e.z = -1.2);
        k::mesh(&mut md, box_g(0.04, 0.7, 0.82, 0.0, 0.35, 0.0), &green_m, up, "");
        k::mesh(&mut md, box_g(0.045, 0.32, 0.5, 0.0, 0.42, 0.0), &win_m, up, "");
    }
    body.add(box_g(0.3, 0.06, 0.6, 1.2, -1.0, -4.2), &metal_m);
    body.add(box_g(0.36, 0.3, 0.5, 1.0, 1.08, -4.2), &green2_m);
    body.add(rod_g([1.1, 1.05, -4.2], [1.45, 1.05, -4.2], 0.06, 0.0), &metal_m);

    // ---- sponsons with the main wheels, nose gear with twin wheels
    const SP: [[f64; 4]; 11] = [
        [0.3, -0.62, -0.95, 1.05],
        [0.65, -0.5, -1.15, 1.08],
        [0.83, -0.49, -1.2, 1.12],
        [0.92, -0.48, -1.23, 1.55],
        [1.05, -0.47, -1.26, 1.88],
        [1.2, -0.47, -1.27, 2.0],
        [2.55, -0.47, -1.28, 2.0],
        [2.68, -0.48, -1.27, 1.45],
        [2.8, -0.5, -1.25, 1.12],
        [3.3, -0.53, -1.2, 1.05],
        [4.0, -0.66, -1.02, 1.0],
    ];
    for s in [-1.0, 1.0] {
        let sr: Vec<Vec<[f64; 3]>> = SP
            .iter()
            .map(|&[z, t, b, xo]| {
                let w = (xo - 0.9) / 2.0;
                shift(
                    &full(&rr(z, t, b, w, m::min(0.2, w), m::min(0.18, w), &[t - 0.1, (t + b) / 2.0, b + 0.1])),
                    s * (0.9 + w),
                    0.0,
                    0.0,
                )
            })
            .collect();
        body.add(loft(&sr, |_, _| 0, 0, 0), &green_m);
        let half: Vec<Vec<[f64; 3]>> =
            sr.iter().enumerate().filter(|(i, _)| i % 2 == 0 || *i == sr.len() - 1).map(|(_, r)| r.clone()).collect();
        far_parts.push(loft(&half, |_, _| 0, 0, 0));
        let [gx, gz] = C::MAIN_WHEEL;
        body.add(box_g(0.03, 0.28, 2.2, s * 1.98, -0.8, 1.7), &green2_m);
        body.add(rod_g([s * (gx - 0.3), -1.22, gz], [s * gx, -1.42, gz], 0.14, 6.0), &metal_m);
        body.add(rod_g([s * 1.5, -0.95, gz - 0.55], [s * gx, -1.42, gz], 0.08, 5.0), &metal_m);
        let mut t = cyl_x(0.38, 0.26, 14.0);
        t.translate(s * gx, -1.42, gz);
        body.add(t, &tyre_m);
        let mut h = cyl_x(0.18, 0.28, 10.0);
        h.translate(s * gx, -1.42, gz);
        body.add(h, &metal_m);
    }
    {
        let nz = C::NOSE_WHEEL;
        body.add(rod_g([0.0, tr.bot(nz) + 0.05, nz], [0.0, -1.5, nz], 0.12, 6.0), &metal_m);
        body.add(box_g(0.8, 0.1, 0.14, 0.0, -1.5, nz), &metal_m);
        for s in [-1.0, 1.0] {
            let mut t = cyl_x(0.3, 0.2, 12.0);
            t.translate(s * 0.35, -1.5, nz);
            body.add(t, &tyre_m);
            let mut h = cyl_x(0.13, 0.22, 8.0);
            h.translate(s * 0.35, -1.5, nz);
            body.add(h, &metal_m);
        }
    }

    // ---- the pylons, the hump along the roof, the engine nacelles
    let fpw = |z: f64| pl(&[[-6.0, 0.2], [-5.7, 0.5], [-5.0, 0.62], [-4.0, 0.56], [-3.1, 0.38], [-2.6, 0.16]], z);
    let apw =
        |z: f64| pl(&[[2.25, 0.3], [2.9, 0.7], [3.8, 0.86], [5.2, 0.86], [5.9, 0.8], [6.5, 0.6], [6.95, 0.42]], z);
    let fp_rings: Vec<Vec<[f64; 3]>> = [-6.0, -5.85, -5.7, -5.5, -5.25, -5.0, -4.6, -4.2, -3.8, -3.4, -3.0, -2.6]
        .iter()
        .map(|&z| {
            let (t, b, w) = (m::max(roof_y(z) + 0.05, tr.top(z)), roof_y(z) - 0.08, fpw(z));
            full(&rr(z, t, b, w, m::min(0.32, w), 0.05, &[t - 0.3, t - 0.5, t - 0.7]))
        })
        .collect();
    let fp = loft(&fp_rings, |_, _| 0, 0, 0);
    body.add(fp.clone(), &green_m);
    far_parts.push(fp);
    body.add(box_g(0.5, 0.22, 6.0, 0.0, 1.06, -0.2), &green2_m);
    body.add(box_g(0.56, 0.05, 6.0, 0.0, 0.97, -0.2), &dark_m);
    let ap_rings: Vec<Vec<[f64; 3]>> = [2.25, 2.5, 2.8, 3.1, 3.4, 3.8, 4.2, 4.6, 5.0, 5.4, 5.8, 6.2, 6.6, 6.85, 6.97]
        .iter()
        .map(|&z| {
            let t = m::max(roof_y(z) + 0.05, tr.top(z));
            let b = if z > 6.4 { tr.bot(z) + 0.04 } else { m::min(roof_y(z) - 0.08, tr.bot(z) + 0.3) };
            let w = apw(z);
            full(&rr(z, t, b, w, m::min(0.36, w), 0.05, &[t - 0.4, t - 0.8, t - 1.1]))
        })
        .collect();
    let ap = loft(&ap_rings, |_, _| 0, 0, 0);
    body.add(ap.clone(), &green_m);
    far_parts.push(ap);
    let mut engines = [g; 2];
    let mut heat = [String::new(), String::new()];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let eg = group(&mut md, g, "engine", s * 0.80, 1.18, 3.9);
        k::mesh(&mut md, cyl_z(0.34, 0.36, 2.2, 14.0, false), &green_m, eg, "");
        k::mesh(&mut md, sph_g(0.34, 0.0, 0.0, -1.1, 1.0, 1.0, 0.5, 12.0, 6.0), &green2_m, eg, "");
        let mut sc = circle_geometry(0.24, 12.0, 0.0, PI * 2.0);
        sc.rotate_y(PI);
        sc.translate(0.0, 0.0, -1.22);
        k::mesh(&mut md, sc, &dark_m, eg, "");
        k::mesh(&mut md, box_g(0.04, 0.5, 1.8, -s * 0.3, -0.05, 0.0), &green2_m, eg, "");
        let ex = group(&mut md, eg, "exhaust", s * 0.2, 0.05, 1.15);
        rot(&mut md, ex, |e| e.y = s * 0.35);
        let mut pipe = cyl_z(0.26, 0.28, 0.5, 12.0, true);
        pipe.translate(0.0, 0.0, 0.2);
        let pm = m_mat(&mut md, 0x3c3834, &Opts { shininess: Some(40.0), side: Some(Side::Double), ..Opts::default() });
        k::mesh(&mut md, pipe, &pm, ex, "");
        let hm = b_mat(&mut md, 0x000000, BOpts::default());
        let ht = k::mesh(&mut md, circle_geometry(0.24, 12.0, 0.0, PI * 2.0), &hm, ex, "exhaustGlow");
        md.graph[ht].position.z = 0.24;
        body.add(box_g(0.03, 0.55, 1.2, s * 1.14, 0.75, 4.8), &soot_m);
        engines[i] = eg;
        heat[i] = hm;
    }
    for s in [-1.0, 1.0] {
        body.add(rod_g([s * 0.4, 0.62, -6.1], [s * 0.4, 0.62, -6.75], 0.025, 4.0), &metal_m);
    }
    body.add(box_g(0.03, 0.4, 0.3, 0.0, 1.35, 1.0), &black_m);
    body.add(rod_g([0.0, -1.28, -2.0], [0.0, -1.6, -1.7], 0.02, 4.0), &black_m);
    body.add(box_g(0.03, 0.22, 0.3, 0.0, -1.4, 0.5), &black_m);

    // ---- the two pilots, their seats and the panel (cockpitBits); the crew chief at the ramp
    let mut ck = Bucket::new();
    let helmet_g = |r: f64| {
        sphere_geometry_with(SphereParams {
            radius: r,
            width_segments: 8.0,
            height_segments: 5.0,
            phi_start: 0.0,
            phi_length: PI * 2.0,
            theta_start: 0.0,
            theta_length: 1.9,
        })
    };
    let seated = |ck: &mut Bucket, x: f64, y: f64, z: f64, rot_y: f64| {
        let p = |mut geo: BufferGeometry| {
            geo.rotate_y(rot_y);
            geo.translate(x, y, z);
            geo
        };
        ck.add(p(box_g(0.36, 0.14, 0.42, 0.0, 0.06, -0.17)), &suit);
        ck.add(p(box_g(0.34, 0.36, 0.13, 0.0, -0.14, -0.42)), &suit);
        ck.add(p(box_g(0.38, 0.5, 0.24, 0.0, 0.36, 0.02)), &suit);
        ck.add(p(box_g(0.41, 0.36, 0.27, 0.0, 0.4, 0.0)), &vest);
        ck.add(p(sph(0.095, 0.0, 0.72, -0.04)), &skin);
        let mut hg = helmet_g(0.135);
        hg.translate(0.0, 0.75, 0.0);
        ck.add(p(hg), &helmet);
        ck.add(p(box_g(0.2, 0.06, 0.04, 0.0, 0.73, -0.13)), &visor);
        for kk in [-1.0, 1.0] {
            ck.add(p(rod_g([kk * 0.22, 0.55, 0.0], [kk * 0.12, 0.42, -0.4], 0.09, 0.0)), &suit);
        }
    };
    for s in [-1.0, 1.0] {
        seated(&mut ck, s * 0.5, -0.5, -5.55, 0.0);
        ck.add(box_g(0.5, 0.06, 0.5, s * 0.5, -0.54, -5.55), &dark_m);
        ck.add(box_g(0.5, 0.8, 0.08, s * 0.5, -0.1, -5.28), &dark_m);
    }
    ck.add(box_g(1.9, 0.5, 0.1, 0.0, -0.18, -6.2), &black_m);
    ck.add(box_g(2.0, 0.05, 0.36, 0.0, 0.09, -6.12), &black_m);
    ck.add(box_g(0.4, 0.5, 0.9, 0.0, -0.75, -5.7), &dark_m);
    let cockpit_bits = ck.flush(&mut md, g, "cockpitBits");
    let standing = |bk: &mut Bucket, visor_box: bool, right_arm: [[f64; 3]; 2], left_arm: [[f64; 3]; 2]| {
        bk.add(box_g(0.17, 0.8, 0.2, -0.1, 0.4, 0.0), &suit);
        bk.add(box_g(0.17, 0.8, 0.2, 0.1, 0.4, 0.0), &suit);
        bk.add(box_g(0.4, 0.55, 0.26, 0.0, 1.08, 0.0), &suit);
        bk.add(box_g(0.43, 0.4, 0.29, 0.0, 1.12, 0.0), &vest);
        bk.add(sph(0.1, 0.0, 1.48, -0.02), &skin);
        let mut hg = helmet_g(0.14);
        hg.translate(0.0, 1.52, 0.01);
        bk.add(hg, &helmet);
        if visor_box {
            bk.add(box_g(0.2, 0.06, 0.05, 0.0, 1.5, -0.13), &visor);
        }
        bk.add(rod_g(left_arm[0], left_arm[1], 0.09, 0.0), &suit);
        bk.add(rod_g(right_arm[0], right_arm[1], 0.09, 0.0), &suit);
    };
    let chief = group(&mut md, g, "crewChief", 0.55, -0.95, 3.4);
    {
        let mut cb = Bucket::new();
        standing(&mut cb, false, [[0.22, 1.3, 0.0], [0.4, 1.6, 0.2]], [[-0.22, 1.3, 0.0], [-0.32, 0.9, 0.1]]);
        cb.flush(&mut md, chief, "chiefBody");
    }
    rot(&mut md, chief, |e| e.y = PI);
    let mut guns_v: Vec<DoorGun> = Vec::new();
    for (x, z, s) in [(1.1, -4.2, 1.0), (-1.1, -3.9, -1.0)] {
        body.add(rod_g([x - s * 0.05, -0.95, z], [x - s * 0.05, 0.15, z], 0.05, 6.0), &metal_m);
        let yaw = group(&mut md, g, "doorGun", x, 0.2, z);
        let pitch = group(&mut md, yaw, "gunPitch", 0.0, 0.0, 0.0);
        let mut gb = Bucket::new();
        gb.add(box_g(0.1, 0.13, 0.75, 0.0, 0.0, -0.1), &black_m);
        let mut brl = cyl_z(0.03, 0.03, 1.1, 6.0, false);
        brl.translate(0.0, 0.02, -1.0);
        gb.add(brl, &black_m);
        let mut jk = cyl_z(0.06, 0.06, 0.65, 8.0, false);
        jk.translate(0.0, 0.02, -0.75);
        let jm = m_mat(&mut md, 0x22251f, &Opts::default());
        gb.add(jk, &jm);
        let am = m_mat(&mut md, 0x4f5636, &Opts::default());
        gb.add(box_g(0.16, 0.2, 0.3, s * 0.13, -0.12, 0.0), &am);
        gb.add(box_g(0.06, 0.12, 0.08, 0.0, -0.04, 0.32), &black_m);
        gb.add(box_g(0.22, 0.03, 0.03, 0.0, -0.02, 0.36), &metal_m);
        gb.flush(&mut md, pitch, "m2");
        let fl = flash_mesh(&mut md, 0xffc860, 0.3, 0.7, 0.02, -1.85, pitch, "flash");
        let gn = group(&mut md, g, "gunner", x - s * 0.45, -0.95, z + 0.45);
        {
            let mut nb = Bucket::new();
            standing(&mut nb, true, [[0.22, 1.3, 0.0], [0.1, 1.15, -0.4]], [[-0.22, 1.3, 0.0], [-0.1, 1.15, -0.4]]);
            nb.flush(&mut md, gn, "gunnerBody");
        }
        let y0 = if s > 0.0 { -PI / 2.0 } else { PI / 2.0 };
        rot(&mut md, gn, |e| e.y = y0);
        guns_v.push(DoorGun { yaw, pitch, fl, gn, s, y0, cy: y0, cp: -0.35 });
    }
    let struts: Vec<(ObjId, f64)> = [-1.0, 1.0]
        .iter()
        .map(|&s| (k::mesh(&mut md, cyl_z(0.05, 0.05, 1.0, 6.0, false), &metal_m, g, "rampStrut"), s * 0.9))
        .collect();

    // ---- the ramp: a panel hinged at the cabin floor
    let [hx, hy, hz] = C::RAMP_HINGE;
    let l = C::RAMP_LEN;
    let ramp = group(&mut md, g, "ramp", hx, hy, hz);
    {
        let mut rb = Bucket::new();
        rb.add(box_g(2.0, 0.08, l, 0.0, -0.04, l / 2.0), &green_m);
        rb.add(box_g(1.9, 0.02, l - 0.1, 0.0, 0.01, l / 2.0), &floor_m);
        for s in [-1.0, 1.0] {
            rb.add(box_g(0.1, 0.25, l, s * 0.98, 0.1, l / 2.0), &green2_m);
        }
        let mut z = 0.3;
        while z < l {
            rb.add(box_g(1.8, 0.02, 0.05, 0.0, 0.03, z), &metal_m);
            z += 0.45;
        }
        rb.flush(&mut md, ramp, "rampPanel");
    }

    // ---- rotors: tilted masts, articulated 3-blade heads, blur discs
    let rt = C::R - 0.37;
    let blade_body =
        slab3(&[[0.7, -0.12, 0.07], [rt, -0.12, 0.055], [rt, 0.34, 0.015], [0.7, 0.34, 0.015]], |a, b, w| [a, w, b]);
    let blade_tip =
        slab3(&[[rt, -0.12, 0.055], [C::R, -0.12, 0.05], [C::R, 0.34, 0.012], [rt, 0.34, 0.015]], |a, b, w| [a, w, b]);
    let mut rotor = |md: &mut Model, name: &str, hub: [f64; 3], dir: f64, front: bool| -> Rotor {
        let mast = group(md, g, name, hub[0], hub[1], hub[2]);
        rot(md, mast, |e| e.x = -(if front { C::TILT_F } else { C::TILT_A }));
        {
            let mut mb = Bucket::new();
            let mut sh = cyl_y(0.13, 0.11, 0.6, 10.0, false);
            sh.translate(0.0, -0.28, 0.0);
            mb.add(sh, &metal_m);
            let mut sw = cyl_y(0.32, 0.26, 0.12, 12.0, false);
            sw.translate(0.0, -0.42, 0.0);
            mb.add(sw, &metal_m);
            mb.flush(md, mast, &format!("{name}Mast"));
        }
        let spin = group(md, mast, &format!("{name}Hub"), 0.0, 0.0, 0.0);
        {
            let mut hb = Bucket::new();
            hb.add(cyl_y(0.26, 0.2, 0.22, 12.0, false), &hub_m);
            let mut st = cyl_y(0.08, 0.08, 0.3, 8.0, false);
            st.translate(0.0, 0.25, 0.0);
            hb.add(st, &metal_m);
            for kk in 0..3 {
                let a = kk as f64 * 2.0 * PI / 3.0;
                let mut arm = box_g(0.5, 0.12, 0.18, 0.4, 0.0, 0.0);
                arm.rotate_y(a);
                hb.add(arm, &hub_m);
                let mut dmp = cyl_x(0.06, 0.45, 6.0);
                dmp.translate(0.45, 0.02, 0.17);
                dmp.rotate_y(a);
                hb.add(dmp, &black_m);
            }
            hb.flush(md, spin, &format!("{name}HubParts"));
        }
        let mut bl = [Blade { flap: g, pitch: g, a0: 0.0 }; 3];
        for (kk, b) in bl.iter_mut().enumerate() {
            let a0 = kk as f64 * 2.0 * PI / 3.0;
            let arm = group(md, spin, "arm", 0.0, 0.0, 0.0);
            rot(md, arm, |e| e.y = a0);
            let flap = group(md, arm, "flap", 0.62, 0.0, 0.0);
            let pitch = group(md, flap, "pitch", 0.0, 0.0, 0.0);
            let mut bb = blade_body.clone();
            bb.translate(-0.62, 0.0, 0.0);
            k::mesh(md, bb, &blade_m, pitch, "blade");
            let mut bt = blade_tip.clone();
            bt.translate(-0.62, 0.0, 0.0);
            k::mesh(md, bt, &tip_m, pitch, "bladeTip");
            k::mesh(md, box_g(0.4, 0.09, 0.3, -0.3, 0.0, 0.1), &metal_m, pitch, "cuff");
            *b = Blade { flap, pitch, a0 };
        }
        let disc_g = group(md, mast, &format!("{name}Disc"), 0.0, 0.0, 0.0);
        let dm = b_mat(md, 0x181a17, BOpts::disc(0.0));
        let tm = b_mat(md, 0xd8b020, BOpts::disc(0.0));
        let d1 = k::mesh(md, ring_geo(0.8, rt, 48), &dm, disc_g, "disc");
        let d2 = k::mesh(md, ring_geo(rt, C::R, 48), &tm, disc_g, "discTips");
        md.scene.meshes.get_mut(&d1).unwrap().render_order = 2.0;
        md.scene.meshes.get_mut(&d2).unwrap().render_order = 2.0;
        Rotor { mast, spin, bl, dir, disc_g, dm, tm, psi: random() * 6.0 }
    };
    let rf = rotor(&mut md, "rotorF", C::HUB_F, 1.0, true);
    let ra = rotor(&mut md, "rotorA", C::HUB_A, -1.0, false);

    // ---- lights
    let beacon_m = b_mat(&mut md, 0xff2414, BOpts::default());
    let beacon_off = m_mat(&mut md, 0x5a120e, &Opts::default());
    let nav_r = b_mat(&mut md, 0xff2a1a, BOpts::default());
    let nav_g = b_mat(&mut md, 0x2aff5a, BOpts::default());
    let nav_off = m_mat(&mut md, 0x333333, &Opts::default());
    let nav_w = b_mat(&mut md, 0xffffff, BOpts::default());
    let beacons: Vec<ObjId> = [[0.0, tr.top(6.0) + 0.08, 6.0], [0.0, tr.bot(0.8) - 0.06, 0.8]]
        .iter()
        .map(|p| {
            let h = k::mesh(&mut md, sph(0.09, 0.0, 0.0, 0.0), &beacon_off, g, "beacon");
            md.graph[h].position = Vector3::new(p[0], p[1], p[2]);
            h
        })
        .collect();
    let navs: Vec<(ObjId, String)> = [(-2.06, -0.75, 1.7, nav_r), (2.06, -0.75, 1.7, nav_g), (0.0, 2.25, 7.03, nav_w)]
        .into_iter()
        .map(|(x, y, z, on)| {
            let n = k::mesh(&mut md, sph(0.06, 0.0, 0.0, 0.0), &nav_off, g, "nav");
            md.graph[n].position = Vector3::new(x, y, z);
            (n, on)
        })
        .collect();
    let lens_m = b_mat(&mut md, 0x3a3a34, BOpts::default());
    let lens = k::mesh(&mut md, circle_geometry(0.14, 10.0, 0.0, PI * 2.0), &lens_m, g, "landingLight");
    md.graph[lens].position = Vector3::new(0.0, -1.29, -5.6);
    rot(&mut md, lens, |e| e.x = PI / 2.0);

    // ---- markings (1980 USMC): MARINES, the national insignia, EM tail code + modex, BuNo, nose modex
    let modex = format!("{:0>2}", o.modex);
    let buno = &o.buno;
    let canvases = vec![
        canvas("marines", 512, 64, &text_recipe("MARINES", "#101010", "bold 54px sans-serif")),
        canvas("insig", 256, 96, "modelkit.js drawInsignia: the 1980 US national insignia, full colour"),
        canvas(
            &format!("em{modex}"),
            256,
            128,
            &text_recipe(&format!("EM {modex}"), "#101010", "bold 92px sans-serif"),
        ),
        canvas(
            &format!("buno{buno}"),
            256,
            48,
            &text_recipe(&format!("BuNo {buno}"), "#141414", "bold 30px sans-serif"),
        ),
        canvas(&format!("nose{modex}"), 128, 96, &text_recipe(&modex, "#101010", "bold 80px sans-serif")),
    ];
    for s in [-1.0, 1.0] {
        let d = decal(&mut md, "marines", 2.6, 0.33);
        side_decal(&mut md, g, d, s, s * 1.128, 0.42, if s > 0.0 { 0.6 } else { 0.2 }, 0.0);
        let d = decal(&mut md, "insig", 1.5, 0.56);
        side_decal(&mut md, g, d, s, s * 1.13, -0.45, -1.2, 0.0);
        let d = decal(&mut md, &format!("em{modex}"), 1.2, 0.6);
        side_decal(&mut md, g, d, s, s * 0.78, 2.05, 4.6, -s * 0.08);
        let d = decal(&mut md, &format!("buno{buno}"), 1.0, 0.19);
        side_decal(&mut md, g, d, s, s * 1.06, 0.62, 6.2, 0.0);
        let d = decal(&mut md, &format!("nose{modex}"), 0.5, 0.38);
        side_decal(&mut md, g, d, s, s * 1.12, -0.6, -5.2, 0.0);
    }
    body.flush(&mut md, g, "airframe");

    // ---- levels: past 700 m the airframe is one coarse draw; every other part dissolves out by 700 m
    let near = group(&mut md, g, "skinLOD0", 0.0, 0.0, 0.0);
    let far = group(&mut md, g, "skinLOD2", 0.0, 0.0, 0.0);
    k::mesh(&mut md, merge(&mut far_parts), &green_m, far, "farBody");
    let mut lods = Vec::new();
    for ob in md.graph.subtree(g) {
        if md.scene.meshes.contains_key(&ob) && md.graph[ob].parent() != Some(far) {
            lods.extend(lod::detail(&mut md, ob, 700.0, 0.0));
        }
    }
    lods.push(lod::create_lod(&mut md, g, &[(near, Some(700.0)), (far, None)]));

    let a = -C::RAMP_DOWN;
    let ramp_end = Vector3::new(hx, hy - m::sin(-C::RAMP_DOWN) * l, hz + m::cos(a) * l);
    let gun_pos = [md.graph[guns_v[0].yaw].position, md.graph[guns_v[1].yaw].position];
    let mut c = Ch46 {
        model: md,
        ramp,
        chief,
        rotors: [rf, ra],
        guns: [guns_v[0].clone(), guns_v[1].clone()],
        cockpit_bits,
        struts: [struts[0], struts[1]],
        beacons: [beacons[0], beacons[1]],
        navs: [navs[0].clone(), navs[1].clone(), navs[2].clone()],
        heat,
        engines,
        glass_m,
        lens_m,
        beacon_m,
        beacon_off,
        nav_off,
        near,
        far,
        lods,
        ramp_end,
        gun_pos,
        canvases,
    };
    c.animate(&Ch46Look::default(), 0.0, 0.0);
    c
}

impl Ch46 {
    /// `animate(S = {}, dt = 0, time = 0)`
    pub fn animate(&mut self, s: &Ch46Look, dt: f64, time: f64) {
        let md = &mut self.model;
        let nr = s.nr.unwrap_or(0.0);
        let kr = smooth(nr, 0.15, 0.75);
        let cone = -0.05 + (s.cone.unwrap_or(0.06) + 0.05) * kr;
        let coll = s.coll.unwrap_or(0.3);
        for i in 0..2 {
            let r = &mut self.rotors[i];
            let t = if i > 0 { s.a } else { s.f };
            let (tx, ty) = t.unwrap_or((0.0, 0.0));
            r.psi = (r.psi + r.dir * nr * C::OMEGA * dt) % (PI * 2.0);
            let psi = r.psi;
            rot(md, r.spin, |e| e.y = psi);
            for b in &r.bl {
                let a = r.psi + b.a0;
                let (sn, cs) = (m::sin(a), m::cos(a));
                rot(md, b.flap, |e| e.z = cone - tx * sn - ty * cs);
                let dir = r.dir;
                rot(md, b.pitch, |e| e.x = dir * (0.03 + coll * 0.22));
            }
            set_rot(md, r.disc_g, -tx, 0.0, -ty);
            md.graph[r.disc_g].scale.y = cone;
            let dk = smooth(nr, 0.35, 0.9);
            lod::set_base(md, &r.dm, |mm| mm.opacity = 0.15 * dk);
            lod::set_base(md, &r.tm, |mm| mm.opacity = 0.15 * dk);
            md.graph[r.disc_g].visible = dk > 0.01;
        }
        let ramp_s = s.ramp.unwrap_or(0.0);
        rot(md, self.ramp, |e| e.x = -(C::RAMP_UP + (C::RAMP_DOWN - C::RAMP_UP) * clamp(ramp_s, 0.0, 1.0)));
        md.graph[self.chief].visible = ramp_s > 0.5;
        {
            let a = -md.graph[self.ramp].rotation().x;
            let py = C::RAMP_HINGE[1] + m::sin(a) * 1.5;
            let pz = C::RAMP_HINGE[2] + m::cos(a) * 1.5;
            for &(st, ax) in &self.struts {
                let (ay, az) = (-0.15, 4.35);
                let (dy, dz) = (py - ay, pz - az);
                let l = m::hypot2(dy, dz);
                md.graph[st].position = Vector3::new(ax, (ay + py) / 2.0, (az + pz) / 2.0);
                set_rot(md, st, -m::atan2(dy, dz), 0.0, 0.0);
                md.graph[st].scale.z = l;
            }
        }
        let root = md.root;
        for gg in self.guns.iter_mut() {
            let mut y_t = gg.y0;
            let mut p_t = -0.35;
            if let Some(aim) = s.gun_aim
                && aim.length_sq() > 0.5
            {
                let qa = md.graph.get_world_quaternion(root);
                let va = aim.apply_quaternion(qa.invert());
                if va.x * gg.s > 0.1 {
                    y_t = m::atan2(-va.x, -va.z);
                    p_t = clamp(m::asin(clamp(va.y / va.length(), -1.0, 1.0)), -1.0, 0.4);
                }
            }
            let kk = 1.0 - m::exp(-8.0 * dt);
            gg.cy += (y_t - gg.cy) * kk;
            gg.cp += (p_t - gg.cp) * kk;
            let (cy, cp, y0) = (gg.cy, gg.cp, gg.y0);
            rot(md, gg.yaw, |e| e.y = cy);
            rot(md, gg.pitch, |e| e.x = cp);
            rot(md, gg.gn, |e| e.y = y0 + (cy - y0) * 0.6);
            md.graph[gg.fl].visible = s.gun_firing && ((time * 17.0 + gg.s) % 1.0) < 0.5;
        }
        let live = s.run || nr > 0.05;
        let fl = live && (time % 1.1) < 0.1;
        for &b in &self.beacons {
            // (the JS assigns the base materials: the LOD range view the build gave these meshes is dropped)
            md.scene.meshes.get_mut(&b).unwrap().material =
                if fl { self.beacon_m.clone() } else { self.beacon_off.clone() };
            let sc = if fl { 1.6 } else { 1.0 };
            md.graph[b].scale = Vector3::new(sc, sc, sc);
        }
        for (n, on) in &self.navs {
            md.scene.meshes.get_mut(n).unwrap().material = if live { on.clone() } else { self.nav_off.clone() };
        }
        let lc = Color::from_hex((if s.light { 0xfff6d8 } else { 0x3a3a34 }) as f64);
        lod::set_base(md, &self.lens_m, |mm| mm.color = lc);
        let h = clamp((s.n1.unwrap_or(0.0) - 0.45) / 0.55, 0.0, 1.0);
        let hc = Color { r: 0.05 + 0.07 * h, g: 0.045 + 0.02 * h, b: 0.04 };
        for hm in &self.heat {
            lod::set_base(md, hm, |mm| mm.color = hc);
        }
    }
}
