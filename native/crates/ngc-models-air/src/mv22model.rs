//! `game/js/units/air/rotary/mv22model.js`: the MV-22B Osprey as the RUNAWAY run it, as data (fitted to the 1990 NPS
//! thesis three-view: the JS's fit, not re-fitted). Moving parts: the nacelles tilt about the wing tips, the
//! proprotors spin (three twisted blades that feather, flap and fold back along the nacelle), the wing swings 90 deg on
//! its ring to stow, the gear retracts, the rear ramp, flaperons, elevator, rudders. The refit: two-tone grey with
//! ceramic primer patches, cyan IFF strips and seams, a sensor ball under the nose, machine glyphs stencilled over the
//! old markings (canvases: [`MV22_CANVASES`]). No LOD (the JS gives it none).

use crate::meshkit as k;
use crate::rotarykit::{
    BOpts, Bucket, b_mat, box_g, canvas, clamp, cyl_x, cyl_y, decal, full, geom, glass, group, loft, m_mat, qh,
    ring_geo, rod_g, rot, rr, set_rot, shift, side_decal, slab3, slab4, smooth, sph, sph_g,
};
use ngc_core::jsmath as m;
use ngc_core::three::{Color, ObjId, Vector3};
use ngc_geo::gamemats::{DetailSpec, Opts, Rk};
use ngc_geo::primitives::{SphereParams, sphere_geometry_with};
use ngc_geo::{BufferGeometry, Model, Side};
use std::f64::consts::PI;

/// `MV22M`
pub mod mv22m {
    use super::PI;
    pub const GROUND: f64 = -2.22;
    pub const R: f64 = 5.805;
    pub const PIVOT: [f64; 3] = [7.0, 1.9, -0.05];
    pub const MAST: f64 = 1.9;
    pub const OMEGA: f64 = 412.0 * PI / 30.0;
    pub const RAMP_HINGE: [f64; 3] = [0.0, -1.25, 4.6];
    pub const RAMP_LEN: f64 = 3.1;
}
use mv22m as C;

const LV: [f64; 3] = [0.6, 0.0, -0.6];

/// `bladeGeo(r0, r1, n = 12)`: a proprotor blade (lens sections along the span, chord tapering, ~47 deg of twist).
pub fn blade_geo(r0: f64, r1: f64, n: usize) -> BufferGeometry {
    let mut st: Vec<[[f64; 3]; 4]> = Vec::new();
    for i in 0..=n {
        let u = i as f64 / n as f64;
        let r = r0 + (r1 - r0) * u;
        let c = 0.95 - 0.42 * u;
        let t = 0.62 * (1.0 - u) - 0.2 * u * u;
        let th = 0.075 * (1.0 - u) + 0.02;
        let (ct, sn) = (m::cos(t), m::sin(t));
        let p = |zc: f64, yc: f64| [r, yc * ct + zc * sn, -yc * sn + zc * ct];
        st.push([p(-0.42 * c, 0.0), p(0.05 * c, th / 2.0), p(0.58 * c, 0.0), p(0.05 * c, -th / 2.0)]);
    }
    let mut pos: Vec<f64> = Vec::new();
    let mut push = |pts: &[[f64; 3]]| {
        for q in pts {
            pos.extend_from_slice(q);
        }
    };
    for i in 0..n {
        for kk in 0..4 {
            let (a, b, c, d) = (st[i][kk], st[i][(kk + 1) % 4], st[i + 1][(kk + 1) % 4], st[i + 1][kk]);
            push(&[a, b, c, a, c, d]);
        }
    }
    for (s, f) in [(st[0], true), (st[n], false)] {
        let [a, b, c, d] = s;
        if f { push(&[a, c, b, a, d, c]) } else { push(&[a, b, c, a, c, d]) }
    }
    geom(&pos, &[])
}

/// `FUS`: [z, top, bottom, half width, rt, rb]
fn fus() -> Vec<[f64; 6]> {
    let mut f = vec![
        [-6.58, -0.86, -0.92, 0.05, 0.05, 0.05],
        [-6.45, -0.62, -1.3, 0.5, 0.32, 0.3],
        [-6.2, -0.42, -1.55, 0.82, 0.45, 0.38],
        [-5.6, -0.16, -1.7, 1.06, 0.5, 0.36],
        [-4.9, 0.55, -1.72, 1.14, 0.5, 0.34],
        [-4.3, 0.8, -1.72, 1.17, 0.48, 0.3],
        [-3.85, 0.92, -1.72, 1.18, 0.47, 0.3],
        [-3.3, 0.98, -1.72, 1.19, 0.46, 0.3],
    ];
    for z in [-2.4, -1.2, 0.0, 1.2, 2.4] {
        f.push([z, 1.05, -1.72, 1.2, 0.46, 0.3]);
    }
    f.extend_from_slice(&[
        [3.3, 1.05, -1.72, 1.2, 0.46, 0.3],
        [3.9, 1.05, -1.66, 1.19, 0.46, 0.3],
        [4.6, 1.03, -1.38, 1.16, 0.46, 0.3],
        [5.6, 1.0, -1.0, 1.1, 0.44, 0.28],
        [6.7, 0.97, -0.6, 1.06, 0.42, 0.26],
        [7.6, 0.94, -0.26, 1.04, 0.38, 0.22],
        [8.55, 0.9, 0.3, 0.98, 0.24, 0.14],
    ]);
    f
}

/// `skinMat(z0, z1, qh, s)`: 0 grey, 1 glass, 2 dark grey (upper), 3 ceramic primer patch, -1 a hole
fn skin_mat(z0: f64, z1: f64, qh: usize, s: f64) -> i32 {
    if z0 >= -5.6 && z1 <= -3.85 && (2..=6).contains(&qh) {
        return 1;
    }
    if z0 >= -5.6 && z1 <= -4.9 && (9..=10).contains(&qh) {
        return 1;
    }
    if s > 0.0 && z0 >= -3.3 && z1 <= -2.4 && (5..=11).contains(&qh) {
        return -1;
    }
    if z0 >= 4.6 && z1 <= 7.6 && qh >= 11 {
        return -1;
    }
    if qh <= 2 {
        return 2;
    }
    if (z0 >= -1.2 && z1 <= 0.0 && s < 0.0 && (5..=8).contains(&qh))
        || (z0 >= 3.3 && z1 <= 4.6 && s > 0.0 && (4..=6).contains(&qh))
    {
        return 3;
    }
    0
}

/// The canvases the decals name (drawn once per key in the JS; the drawing is the renderer's). The glyph's spray
/// dots draw `Math.random` (600 draws per drawing: the first build in a JS process draws 1800 after the rotors').
pub fn mv22_canvases() -> Vec<crate::meshkit::CanvasTex> {
    const GLYPH: &str = "a crude machine stencil (#111, alpha 0.92): six bars and three circles over the width, 300 \
                         random 1.5 px spray dots (Math.random)";
    vec![
        canvas(
            "rwglyph",
            512,
            96,
            &format!(
                "mv22model.js ghost: 'MARINES' bold 60px sans-serif rgba(30,30,30,0.35) under a rgba(200,198,188,0.9) panel (5 %..95 % x 20 %..80 %), then {GLYPH}"
            ),
        ),
        canvas("rwglyph2", 256, 128, &format!("mv22model.js glyph: {GLYPH}")),
        canvas("rwfin", 256, 256, &format!("mv22model.js: a #5ff2ff band (10 %..90 % x 42 %..58 %), then {GLYPH}")),
    ]
}
/// The canvases' names (for the program).
pub const MV22_CANVASES: [&str; 3] = ["rwglyph", "rwglyph2", "rwfin"];

/// A proprotor blade's hinges (`{ fold, pitch }`; the arm is the fold's parent).
#[derive(Clone, Copy, Debug)]
pub struct PropBlade {
    pub arm: ObjId,
    pub fold: ObjId,
    pub pitch: ObjId,
}

/// A nacelle (`parts.nacelles[i]`).
#[derive(Clone, Debug)]
pub struct Nacelle {
    pub piv: ObjId,
    pub hub: ObjId,
    pub spin: ObjId,
    pub blades: [PropBlade; 3],
    pub disc_g: ObjId,
    pub dm: String,
    pub s: f64,
    pub psi: f64,
}

/// What `animate(S, dt, time)` reads (`S = {}`: every field absent).
#[derive(Clone, Debug, Default)]
pub struct Mv22Look {
    /// `S.nr`: rotor speed over the nominal (`ngc_sim::RotaryView::rotor / MV22M.OMEGA`)
    pub nr: Option<f64>,
    /// `S.nac`: the nacelles (rad from the horizontal; `?? PI / 2`; `RotaryView::nacelle`)
    pub nac: Option<f64>,
    /// `S.fold`: 0 spread .. 1 blades folded, wing stowed (`RotaryView::fold`)
    pub fold: Option<f64>,
    pub coll: Option<f64>,
    /// `S.tR`, `S.tL`: the right and left tip-path plane tilts (tx, ty)
    pub t_r: Option<(f64, f64)>,
    pub t_l: Option<(f64, f64)>,
    /// `S.th75`: the blades' angle at 75 % radius (rad)
    pub th75: Option<f64>,
    /// `S.gear` 0 up .. 1 down (`?? 1`)
    pub gear: Option<f64>,
    /// `S.ramp` 0 up .. 1 down (`RotaryView::ramp`)
    pub ramp: Option<f64>,
    pub flap: Option<f64>,
    pub el: Option<f64>,
    pub rud: Option<f64>,
    pub ail: Option<f64>,
    /// `S.run` (`?? true`): the beacons flash
    pub run: Option<bool>,
}

/// `buildMV22Mesh()`'s result.
pub struct Mv22 {
    pub model: Model,
    pub nacelles: [Nacelle; 2],
    pub wing: ObjId,
    pub ramp: ObjId,
    pub nose_gear: ObjId,
    pub mains: [ObjId; 2],
    pub flaperons: [ObjId; 2],
    pub elev: ObjId,
    pub rudders: [ObjId; 2],
    pub beacons: [ObjId; 2],
    pub beacon_m: String,
    pub beacon_off: String,
    pub cyan_m: String,
    pub ramp_up: f64,
    pub ramp_down: f64,
    /// the lowered ramp's lip on the ground (local)
    pub ramp_end: Vector3,
    pub canvases: Vec<crate::meshkit::CanvasTex>,
}

fn role(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}
fn shin(s: f64) -> Opts<'static> {
    Opts { shininess: Some(s), ..Opts::default() }
}

/// `buildMV22Mesh()`. `random` is the game's `Math.random`: the proprotors' start phase (two draws; the JS's
/// canvases draw more, see [`mv22_canvases`]).
pub fn build_mv22_mesh(random: &mut dyn FnMut() -> f64) -> Mv22 {
    let fus = fus();
    let fz: Vec<f64> = fus.iter().map(|f| f[0]).collect();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "mv22".into();
    let det = Opts { rk: Rk::Spec { role: None, detail: DetailSpec::Base }, ..Opts::default() };
    let grey_m = m_mat(&mut md, 0x98a0a6, &det);
    let grey2_m = m_mat(&mut md, 0x7a8288, &det);
    let dark_m = m_mat(&mut md, 0x3a3f44, &Opts::default());
    let primer_m = m_mat(&mut md, 0xd2cfc4, &Opts { shininess: Some(4.0), ..role("flat") });
    let black_m = m_mat(&mut md, 0x141516, &Opts { shininess: Some(6.0), ..role("dark") });
    let metal_m = m_mat(&mut md, 0x4d5256, &shin(50.0));
    let tyre_m = m_mat(&mut md, 0x161616, &shin(4.0));
    let blade_m = m_mat(&mut md, 0x3e4348, &shin(25.0));
    let tip_m = m_mat(&mut md, 0xd8d8d0, &Opts::default());
    let cyan_m = b_mat(&mut md, 0x5ff2ff, BOpts::default());
    let _cyan_dim = b_mat(&mut md, 0x1d6a74, BOpts::default());
    let soot_m = m_mat(&mut md, 0x34302c, &shin(4.0));
    let glass_m = glass(&mut md, 0x7f9aa8, 0.35);
    let inner_m = m_mat(&mut md, 0x3a3f44, &Opts { side: Some(Side::Back), ..role("flat") });
    let floor_m = m_mat(&mut md, 0x2a2d30, &role("rubber"));
    let mut body = Bucket::new();

    // ---- fuselage + lining, floor, the machines' racks
    let rings: Vec<Vec<[f64; 3]>> =
        fus.iter().map(|&[z, t, b, w, rt, rb]| full(&rr(z, t, b, w, rt, rb, &LV))).collect();
    let skin = loft(&rings, |r, kk| skin_mat(fz[r], fz[r + 1], qh(kk), if kk < 13 { 1.0 } else { -1.0 }), 0, 0);
    k::mesh_multi(&mut md, skin, &[&grey_m, &glass_m, &grey2_m, &primer_m], g, "fuselage");
    let lining = loft(
        &rings[2..],
        |r, kk| {
            let mm = skin_mat(fz[r + 2], fz[r + 3], qh(kk), if kk < 13 { 1.0 } else { -1.0 });
            if mm == 1 { -1 } else { 0 }
        },
        -1,
        -1,
    );
    k::mesh(&mut md, lining, &inner_m, g, "lining");
    body.add(box_g(2.1, 0.05, 9.4, 0.0, -1.25, -0.1), &floor_m);
    for s in [-1.0, 1.0] {
        let mut z = -2.6;
        while z <= 3.6 {
            body.add(box_g(0.1, 1.6, 0.1, s * 1.05, -0.45, z), &dark_m);
            z += 1.1;
        }
    }
    const SP: [[f64; 4]; 6] = [
        [-1.6, -0.6, -1.5, 0.2],
        [-1.0, -0.4, -1.55, 0.55],
        [0.0, -0.35, -1.55, 0.72],
        [2.2, -0.35, -1.55, 0.72],
        [3.2, -0.45, -1.5, 0.55],
        [3.8, -0.65, -1.4, 0.2],
    ];
    for s in [-1.0, 1.0] {
        let sr: Vec<Vec<[f64; 3]>> = SP
            .iter()
            .map(|&[z, t, b, w]| {
                shift(
                    &full(&rr(z, t, b, w, m::min(0.25, w), m::min(0.22, w), &[t - 0.1, (t + b) / 2.0, b + 0.1])),
                    s * 1.75,
                    0.0,
                    0.0,
                )
            })
            .collect();
        body.add(loft(&sr, |_, _| 0, 0, 0), &grey_m);
        body.add(box_g(0.03, 0.08, 4.2, s * 2.48, -0.75, 1.1), &cyan_m);
    }
    body.add(rod_g([0.55, -1.08, -5.5], [0.48, -1.22, -7.8], 0.09, 8.0), &grey2_m);
    body.add(rod_g([0.48, -1.22, -7.8], [0.48, -1.24, -8.15], 0.055, 6.0), &metal_m);
    body.add(rod_g([0.0, -1.52, -6.05], [0.0, -1.62, -6.05], 0.12, 8.0), &dark_m);
    body.add(sph_g(0.2, 0.0, -1.78, -6.05, 1.0, 1.0, 1.0, 12.0, 8.0), &primer_m);
    for [x, y] in [[-0.07, -1.74], [0.07, -1.74], [0.0, -1.84]] {
        body.add(sph_g(0.05, x, y, -6.23, 1.0, 1.0, 0.4, 8.0, 5.0), &cyan_m);
    }
    body.add(rod_g([-0.4, -0.45, -6.0], [-0.4, -0.45, -6.75], 0.035, 4.0), &metal_m);
    body.add(box_g(0.04, 0.5, 0.4, 0.0, 1.28, 4.4), &black_m);
    body.add(box_g(0.04, 0.3, 0.4, 0.0, 1.12, -3.1), &black_m);
    body.add(box_g(1.0, 0.04, 0.08, 0.0, 0.97, -3.55), &cyan_m);
    for s in [-1.0, 1.0] {
        body.add(box_g(0.5, 0.9, 0.5, s * 0.5, -0.7, -4.45), &dark_m);
        body.add(sph_g(0.18, s * 0.5, -0.05, -4.5, 1.0, 1.0, 1.0, 8.0, 5.0), &dark_m);
        body.add(sph_g(0.05, s * 0.5, -0.03, -4.69, 1.0, 1.0, 1.0, 6.0, 4.0), &cyan_m);
    }

    // ---- tail: the H-tail on the tail cone, the twin fins and rudders, the elevator
    let ht = slab3(&[[8.47, -2.8, 0.14], [9.65, -2.8, 0.12], [9.65, 2.8, 0.12], [8.47, 2.8, 0.14]], |a, b, w| {
        [b, 0.9 + w, a]
    });
    body.add(ht, &grey_m);
    let elev = group(&mut md, g, "elevator", 0.0, 0.9, 9.65);
    k::mesh(&mut md, box_g(5.4, 0.08, 1.25, 0.0, 0.0, 0.63), &grey2_m, elev, "");
    let mut rudders = [g; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let fin = slab3(&[[8.44, -0.35, 0.16], [10.1, -0.35, 0.12], [10.1, 3.3, 0.08], [9.3, 3.3, 0.1]], |a, b, w| {
            [s * 2.8 + w, b, a]
        });
        body.add(fin, &grey_m);
        body.add(box_g(0.03, 0.06, 1.0, s * 2.89, 2.9, 9.6), &cyan_m);
        let rd = group(&mut md, g, "rudder", s * 2.8, -0.2, 10.1);
        k::mesh(&mut md, box_g(0.08, 3.35, 0.48, 0.0, 1.68, 0.24), &grey2_m, rd, "");
        rudders[i] = rd;
    }

    // ---- the wing on its stow ring, flaperons; the nacelles at the tips
    let wing = group(&mut md, g, "wing", 0.0, 1.02, -0.05);
    {
        let mut wb = Bucket::new();
        let mut ring = cyl_y(1.1, 1.1, 0.25, 20.0, false);
        ring.translate(0.0, -0.05, 0.0);
        wb.add(ring, &grey2_m);
        for s in [-1.0, 1.0] {
            let pts: Vec<[f64; 4]> = [[0.2, -1.25, 0.56], [6.4, -1.5, 0.5], [6.4, 1.15, 0.2], [0.2, 1.25, 0.24]]
                .iter()
                .map(|&[a, b, w]| [a * s, b, w, 0.35])
                .collect();
            wb.add(slab4(&pts, |a, b, w| [a, 0.12 + w + a.abs() * 0.055, b]), &grey_m);
            wb.add(box_g(5.6, 0.03, 0.05, s * 3.4, 0.49, -1.12), &cyan_m);
            wb.add(box_g(0.4, 0.02, 1.6, s * 2.0, 0.46, -0.1), &primer_m);
        }
        const DF: [[f64; 4]; 7] = [
            [-2.7, 0.04, 0.0, 0.25],
            [-2.0, 0.3, 0.0, 0.6],
            [-1.3, 0.52, 0.0, 0.74],
            [0.4, 0.56, 0.0, 0.76],
            [1.7, 0.38, 0.0, 0.66],
            [2.8, 0.14, 0.0, 0.4],
            [3.6, 0.04, 0.0, 0.18],
        ];
        let df: Vec<Vec<[f64; 3]>> = DF
            .iter()
            .map(|&[z, t, b, w]| full(&rr(z, t, b - 0.3, w, m::min(0.35, w), 0.05, &[t - 0.1, t - 0.2, t - 0.3])))
            .collect();
        wb.add(loft(&df, |_, _| 0, 0, 0), &grey_m);
        wb.flush(&mut md, wing, "wingParts");
    }
    let mut flaperons = [g; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let f = group(&mut md, wing, "flaperon", s * 3.3, 0.25, 1.2);
        k::mesh(&mut md, box_g(5.6, 0.1, 0.7, 0.0, 0.0, 0.35), &grey2_m, f, "");
        flaperons[i] = f;
    }
    let blade = blade_geo(0.1, 4.75, 12);
    let blade_tip = blade_geo(4.75, 5.25, 2);
    let mut nacelles: Vec<Nacelle> = Vec::new();
    for s in [-1.0, 1.0] {
        let piv = group(&mut md, wing, "nacelle", s * C::PIVOT[0], C::PIVOT[1] - 1.02, 0.0);
        let mut nb = Bucket::new();
        let mut a = cyl_y(0.8, 0.74, 3.9, 16.0, false);
        a.translate(0.0, -0.35, 0.0);
        nb.add(a, &grey_m);
        nb.add(sph_g(0.76, 0.0, -2.3, 0.0, 1.0, 0.5, 1.0, 16.0, 8.0), &grey2_m);
        let mut gb = cyl_y(0.72, 0.82, 0.6, 16.0, false);
        gb.translate(0.0, 1.7, 0.0);
        nb.add(gb, &grey2_m);
        nb.add(box_g(0.5, 1.4, 0.06, 0.0, 0.2, 0.8), &dark_m);
        let mut ex = cyl_y(0.32, 0.36, 0.5, 10.0, false);
        ex.translate(0.0, -2.45, 0.35);
        nb.add(ex, &soot_m);
        nb.add(box_g(0.05, 3.4, 0.05, s * 0.8, -0.3, 0.0), &cyan_m);
        nb.flush(&mut md, piv, "nacelleParts");
        let hub = group(&mut md, piv, "hub", 0.0, C::MAST, 0.0);
        let spin = group(&mut md, hub, "spin", 0.0, 0.0, 0.0);
        {
            let mut hb = Bucket::new();
            let mut sp = sphere_geometry_with(SphereParams {
                radius: 0.64,
                width_segments: 16.0,
                height_segments: 8.0,
                phi_start: 0.0,
                phi_length: PI * 2.0,
                theta_start: 0.0,
                theta_length: PI / 2.0,
            });
            sp.scale(1.0, 1.1, 1.0);
            sp.translate(0.0, 0.12, 0.0);
            hb.add(sp, &grey2_m);
            hb.add(cyl_y(0.62, 0.62, 0.3, 14.0, false), &metal_m);
            hb.flush(&mut md, spin, "spinner");
        }
        let mut blades = [PropBlade { arm: g, fold: g, pitch: g }; 3];
        for (kk, bl) in blades.iter_mut().enumerate() {
            let arm = group(&mut md, spin, "arm", 0.0, 0.0, 0.0);
            rot(&mut md, arm, |e| e.y = kk as f64 * 2.0 * PI / 3.0);
            let fold = group(&mut md, arm, "fold", 0.55, 0.1, 0.0);
            let pitch = group(&mut md, fold, "pitch", 0.0, 0.0, 0.0);
            // (one blade geometry shared by every blade in the JS: a copy per mesh here, the same buffers)
            k::mesh(&mut md, blade.clone(), &blade_m, pitch, "blade");
            k::mesh(&mut md, blade_tip.clone(), &tip_m, pitch, "bladeTip");
            k::mesh(&mut md, box_g(0.45, 0.16, 0.34, 0.05, 0.0, 0.0), &metal_m, pitch, "cuff");
            *bl = PropBlade { arm, fold, pitch };
        }
        let disc_g = group(&mut md, hub, "disc", 0.0, 0.0, 0.0);
        let dm = b_mat(&mut md, 0x2a2d30, BOpts::disc(0.0));
        let d1 = k::mesh(&mut md, ring_geo(0.7, C::R, 48), &dm, disc_g, "");
        md.scene.meshes.get_mut(&d1).unwrap().render_order = 2.0;
        nacelles.push(Nacelle { piv, hub, spin, blades, disc_g, dm, s, psi: random() * 6.0 });
    }

    // ---- gear: nose (retracts forward) and mains (into the sponsons), twin wheels each
    let g0 = C::GROUND;
    let nose_gear = group(&mut md, g, "noseGear", 0.0, -1.45, -5.6);
    {
        let mut nb = Bucket::new();
        nb.add(rod_g([0.0, 0.0, 0.0], [0.0, g0 + 1.45 + 0.32, 0.0], 0.16, 8.0), &metal_m);
        for x in [-0.2, 0.2] {
            let mut t = cyl_x(0.32, 0.18, 12.0);
            t.translate(x, g0 + 1.45 + 0.32, 0.0);
            nb.add(t, &tyre_m);
        }
        nb.flush(&mut md, nose_gear, "noseGearParts");
    }
    let mut mains = [g; 2];
    for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
        let mg = group(&mut md, g, "mainGear", s * 2.32, -1.3, 1.0);
        let mut mb = Bucket::new();
        mb.add(rod_g([0.0, 0.0, 0.0], [0.0, g0 + 1.3 + 0.4, 0.0], 0.2, 8.0), &metal_m);
        for z in [-0.25, 0.25] {
            let mut t = cyl_x(0.4, 0.28, 14.0);
            t.translate(0.0, g0 + 1.3 + 0.4, z);
            mb.add(t, &tyre_m);
        }
        mb.flush(&mut md, mg, "mainParts");
        mains[i] = mg;
    }

    // ---- the rear ramp
    let [hx, hy, hz] = C::RAMP_HINGE;
    let l = C::RAMP_LEN;
    let ramp = group(&mut md, g, "ramp", hx, hy, hz);
    {
        let mut rb = Bucket::new();
        rb.add(box_g(2.3, 0.1, l, 0.0, -0.05, l / 2.0), &grey_m);
        rb.add(box_g(2.1, 0.02, l - 0.1, 0.0, 0.01, l / 2.0), &floor_m);
        let mut z = 0.3;
        while z < l {
            rb.add(box_g(2.0, 0.02, 0.05, 0.0, 0.03, z), &metal_m);
            z += 0.4;
        }
        rb.flush(&mut md, ramp, "rampPanel");
    }
    let ramp_up = 0.36;
    let ramp_down = -m::asin(m::min(1.0, (hy - g0) / l));

    // ---- lights, markings, the cabin windows
    let beacon_m = b_mat(&mut md, 0xff2414, BOpts::default());
    let beacon_off = m_mat(&mut md, 0x5a120e, &Opts::default());
    let mut beacons = [g; 2];
    for (i, p) in [[0.0, 1.1, 5.0], [0.0, -1.78, 0.5]].iter().enumerate() {
        let h = k::mesh(&mut md, sph(0.1, 0.0, 0.0, 0.0), &beacon_off, g, "beacon");
        md.graph[h].position = Vector3::new(p[0], p[1], p[2]);
        beacons[i] = h;
    }
    for s in [-1.0, 1.0] {
        let d = decal(&mut md, "rwglyph", 2.8, 0.52);
        side_decal(&mut md, g, d, s, s * 1.215, 0.25, -0.6, 0.0);
        let d = decal(&mut md, "rwglyph2", 1.0, 0.5);
        side_decal(&mut md, g, d, s, s * 1.085, 0.35, 6.2, 0.0);
        let d = decal(&mut md, "rwfin", 0.9, 0.9);
        side_decal(&mut md, g, d, s, s * 2.9, 2.0, 9.6, 0.0);
    }
    {
        let win_m = m_mat(&mut md, 0x1b2328, &Opts { shininess: Some(90.0), ..role("lamp") });
        for (s, z, plated) in [(-1.0, -2.0, false), (-1.0, 0.3, true), (1.0, -1.6, false), (1.0, 1.3, false)] {
            body.add(box_g(0.03, 0.4, 0.4, s * 1.202, 0.45, z), if plated { &primer_m } else { &win_m });
            body.add(box_g(0.025, 0.48, 0.48, s * 1.198, 0.45, z), &dark_m);
        }
    }
    body.flush(&mut md, g, "airframe");

    let ramp_end = Vector3::new(hx, g0, hz + m::cos(ramp_down) * l);
    let mut v = Mv22 {
        model: md,
        nacelles: [nacelles[0].clone(), nacelles[1].clone()],
        wing,
        ramp,
        nose_gear,
        mains,
        flaperons,
        elev,
        rudders,
        beacons,
        beacon_m,
        beacon_off,
        cyan_m,
        ramp_up,
        ramp_down,
        ramp_end,
        canvases: mv22_canvases(),
    };
    v.animate(&Mv22Look::default(), 0.0, 0.0);
    v
}

impl Mv22 {
    /// `animate(S = {}, dt = 0, time = 0)`
    pub fn animate(&mut self, s: &Mv22Look, dt: f64, time: f64) {
        let md = &mut self.model;
        let nr = s.nr.unwrap_or(0.0);
        let nac = s.nac.unwrap_or(PI / 2.0);
        let fold = clamp(s.fold.unwrap_or(0.0), 0.0, 1.0);
        let coll = s.coll.unwrap_or(0.3);
        for n in self.nacelles.iter_mut() {
            rot(md, n.piv, |e| e.x = -(PI / 2.0 - nac));
            n.psi = (n.psi + n.s * nr * C::OMEGA * dt) % (PI * 2.0);
            let cur = md.graph[n.spin].rotation().y;
            let target = if n.s > 0.0 { 0.0 } else { PI / 3.0 };
            let sy = if fold > 0.0 { cur + (target - cur) * m::min(1.0, dt * 2.0) } else { n.psi };
            rot(md, n.spin, |e| e.y = sy);
            let (tx, ty) = (if n.s > 0.0 { s.t_r } else { s.t_l }).unwrap_or((0.0, 0.0));
            for b in &n.blades {
                let a = md.graph[n.spin].rotation().y + md.graph[b.arm].rotation().y;
                rot(md, b.fold, |e| e.z = (0.03 - tx * m::sin(a) - ty * m::cos(a)) * (1.0 - fold) + fold * -1.35);
                let th = s.th75.unwrap_or(0.1 + coll * 0.3);
                let ns = n.s;
                rot(md, b.pitch, |e| e.x = ns * -(th - 0.3) * (1.0 - fold));
            }
            let dk = smooth(nr, 0.35, 0.9) * (1.0 - fold);
            md.material_mut(&n.dm).unwrap().opacity = 0.18 * dk;
            md.graph[n.disc_g].visible = dk > 0.01;
            set_rot(md, n.disc_g, -tx, 0.0, -ty);
            md.graph[n.disc_g].scale.y = 0.03;
        }
        rot(md, self.wing, |e| e.y = -fold * smooth(fold, 0.55, 1.0) * PI / 2.0);
        let gr = clamp(s.gear.unwrap_or(1.0), 0.0, 1.0);
        rot(md, self.nose_gear, |e| e.x = (1.0 - gr) * 1.6);
        for &mg in &self.mains {
            rot(md, mg, |e| e.x = -(1.0 - gr) * 1.55);
        }
        md.graph[self.nose_gear].visible = gr > 0.02;
        for &mg in &self.mains {
            md.graph[mg].visible = gr > 0.02;
        }
        let (up, down) = (self.ramp_up, self.ramp_down);
        rot(md, self.ramp, |e| e.x = -(up + (down - up) * clamp(s.ramp.unwrap_or(0.0), 0.0, 1.0)));
        let droop = clamp((s.nac.unwrap_or(1.57) - 1.2) / 0.37, 0.0, 1.0) * s.gear.unwrap_or(1.0);
        for (i, &f) in self.flaperons.iter().enumerate() {
            let side = if i > 0 { -1.0 } else { 1.0 };
            rot(md, f, |e| e.x = s.flap.unwrap_or(0.0) * 0.45 + droop * 0.75 + side * s.ail.unwrap_or(0.0) * 0.35);
        }
        rot(md, self.elev, |e| e.x = -s.el.unwrap_or(0.0) * 0.35);
        for &r in &self.rudders {
            rot(md, r, |e| e.y = s.rud.unwrap_or(0.0) * 0.35);
        }
        let fl = (time % 1.3) < 0.1 && s.run.unwrap_or(true);
        for &b in &self.beacons {
            md.scene.meshes.get_mut(&b).unwrap().material =
                if fl { self.beacon_m.clone() } else { self.beacon_off.clone() };
            let sc = if fl { 1.6 } else { 1.0 };
            md.graph[b].scale = Vector3::new(sc, sc, sc);
        }
        md.material_mut(&self.cyan_m).unwrap().color = Color::from_hsl(0.52, 1.0, 0.62 + 0.12 * m::sin(time * 2.1));
    }
}
