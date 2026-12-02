//! The RUNAWAY's ground machines as data, on `units/runaway/rwkit.js` ([`ngc_models_naval::rwkit`]):
//! - `stridermodel.js` [`build_strider`]: the RW-1 STRIDER, rigid segments posed every frame from the sim's
//!   `S.pose()` (strider.js IK: `ngc_war::runaway::strider::Strider::pose`), the XM7 or the coil carbine.
//! - `hovertankmodel.js` [`build_hover_tank`]: the RW-7 hover tank (hull, offset turret and coilgun, sensor head,
//!   point-defence mount, four lift fans, the underglow; its blob shadow a group of its own).
//! - `mbtmodel.js` [`build_mbt`]: the seized M1A2 SEPv3 and T-90M (hull with the running gear, turret, gun, road wheels
//!   and sprockets that turn).
//!
//! Each part is a group (`<name>`) holding its merged, vertex-coloured body mesh (`<name>Body`) and its unlit seams
//! (`<name>Glow`), as the JS's prototypes are (the JS clones one prototype per part; here each build makes its own:
//! the same buffers). The stencil tags are canvases ([`ngc_models_naval::rwkit::stencil_tex`]: the program's).

use crate::rot;
use ngc_core::jsmath as m;
use ngc_core::three::{Euler, ObjId, Order, Quaternion, Vector3};
use ngc_geo::Model;
use ngc_geo::primitives::{circle_geometry, plane_geometry, torus_geometry};
use ngc_models_naval::rwkit::{RwKit, StencilOpts, decal, mat, place_basis, place_seg, r3, rw, rw_mat, stencil_name};
use std::f64::consts::PI;

/// strider.js `STRIDER`: the segment lengths the model reads.
pub mod strider_dims {
    pub const THIGH: f64 = 0.52;
    pub const SHIN: f64 = 0.58;
    pub const HOCK_UP: f64 = 0.4;
    pub const HOCK_BACK: f64 = 0.17;
}
use strider_dims as SD;

fn no() -> Option<(f64, f64, f64, Order)> {
    None
}

// ============================================================================================ RW-1 STRIDER

fn pelvis_kit() -> RwKit {
    let mut k = RwKit::new();
    k.bx(0.30, 0.12, 0.17, 0.0, 0.0, 0.0, rw::COMPOSITE, no());
    k.bx(0.18, 0.1, 0.05, 0.0, -0.02, -0.1, rw::CERAMIC2, r3(0.25, 0.0, 0.0));
    for s in [-1.0, 1.0] {
        k.cyl(0.07, 0.07, 0.09, 10.0, s * 0.15, 0.0, 0.0, rw::JOINT, r3(0.0, 0.0, PI / 2.0));
        k.cyl(0.072, 0.072, 0.02, 10.0, s * 0.2, 0.0, 0.0, rw::CERAMIC, r3(0.0, 0.0, PI / 2.0));
        k.glow_disc(0.022, s * 0.211, 0.0, 0.0, r3(0.0, s * PI / 2.0, 0.0), 8.0);
    }
    k
}

fn torso_kit() -> RwKit {
    let mut k = RwKit::new();
    k.sphere(0.085, 0.0, 0.1, 0.01, rw::COMPOSITE2, 1.0, 0.9, 1.0, 10.0, 7.0);
    k.cyl(0.1, 0.1, 0.035, 12.0, 0.0, 0.1, 0.01, rw::JOINT, no());
    for i in 0..6 {
        let fi = i as f64;
        let c = if i % 2 != 0 { rw::COMPOSITE } else { rw::COMPOSITE2 };
        k.bx(0.07 - fi * 0.002, 0.045, 0.06, 0.0, 0.08 + fi * 0.065, 0.1, c, no());
    }
    k.taper(0.27, 0.2, 0.46, 0.27, 0.32, 0.015, 0.17, -0.01, rw::CERAMIC, r3(0.06, 0.0, 0.0), 0.02, -0.03);
    k.taper(0.2, 0.06, 0.34, 0.05, 0.26, 0.012, 0.19, -0.135, rw::CERAMIC2, r3(-0.18, 0.0, 0.0), 0.0, 0.0);
    k.bx(0.04, 0.2, 0.02, -0.07, 0.34, -0.17, rw::COMPOSITE, r3(-0.18, 0.0, 0.0));
    k.bx(0.5, 0.07, 0.2, 0.0, 0.5, 0.0, rw::COMPOSITE2, no());
    k.bx(0.14, 0.05, 0.16, 0.0, 0.555, 0.0, rw::CERAMIC2, no());
    k.taper(0.17, 0.2, 0.13, 0.17, 0.1, 0.27, 0.47, 0.0, rw::CERAMIC, r3(0.0, 0.0, -0.25), 0.0, 0.0);
    k.taper(0.15, 0.18, 0.11, 0.15, 0.06, 0.3, 0.42, 0.0, rw::CERAMIC2, r3(0.0, 0.0, -0.35), 0.0, 0.0);
    k.sphere(0.06, -0.25, 0.48, 0.0, rw::JOINT, 1.0, 1.0, 1.0, 8.0, 6.0);
    k.bx(0.018, 0.3, 0.018, -0.2, 0.68, 0.07, rw::COMPOSITE, r3(0.0, 0.0, 0.12));
    k.bx(0.05, 0.035, 0.07, -0.22, 0.83, 0.07, rw::COMPOSITE2, no());
    k.glow_box(0.012, 0.012, 0.04, -0.22, 0.85, 0.04, no());
    k.bx(0.24, 0.28, 0.13, 0.0, 0.36, 0.17, rw::COMPOSITE, no());
    k.bx(0.25, 0.04, 0.14, 0.0, 0.51, 0.17, rw::CERAMIC2, no());
    for x in [-0.07, 0.0, 0.07] {
        k.glow_box(0.012, 0.16, 0.004, x, 0.35, 0.237, no());
    }
    k.cyl(0.035, 0.025, 0.16, 6.0, 0.0, 0.6, 0.0, rw::JOINT, no());
    k.strip([-0.19, 0.42, -0.14], [-0.12, 0.2, -0.13], 0.01, 0.006);
    k.strip([0.22, 0.42, -0.13], [0.15, 0.2, -0.12], 0.01, 0.006);
    k.strip([0.012, 0.42, -0.19], [0.012, 0.22, -0.155], 0.008, 0.006);
    k.glow_box(0.17, 0.008, 0.008, 0.0, 0.1, -0.095, no());
    k.bx(0.08, 0.05, 0.004, 0.11, 0.25, -0.155, rw::CERAMIC_DIRT, r3(-0.15, 0.0, 0.0));
    k.bx(0.05, 0.03, 0.004, -0.13, 0.36, -0.15, rw::CERAMIC_DIRT, r3(-0.2, 0.0, 0.1));
    for i in 0..7 {
        let fi = i as f64;
        k.bx(
            0.006 + (i % 3) as f64 * 0.004,
            0.05,
            0.003,
            0.1 + fi * 0.013,
            0.4,
            -0.172,
            rw::GLYPH,
            r3(-0.18, 0.0, 0.0),
        );
    }
    k
}

fn head_kit() -> RwKit {
    let mut k = RwKit::new();
    let fwd = r3(-PI / 2.0, 0.0, 0.0);
    k.taper(0.16, 0.12, 0.1, 0.075, 0.32, 0.0, 0.0, 0.14, rw::CERAMIC, fwd, 0.0, 0.0);
    k.taper(0.12, 0.05, 0.08, 0.035, 0.26, 0.0, -0.06, 0.12, rw::COMPOSITE2, fwd, 0.0, 0.0);
    k.bx(0.1, 0.05, 0.02, 0.0, 0.0, -0.185, rw::LENS_DARK, no());
    k.bx(0.105, 0.012, 0.2, 0.0, 0.0, -0.08, rw::LENS_DARK, no());
    k.taper(0.07, 0.02, 0.05, 0.015, 0.24, 0.03, 0.05, 0.1, rw::CERAMIC2, fwd, 0.0, 0.0);
    k.cyl(0.026, 0.026, 0.02, 10.0, -0.022, 0.0, -0.19, rw::COMPOSITE, r3(PI / 2.0, 0.0, 0.0));
    k.glow_disc(0.018, -0.022, 0.0, -0.2005, r3(0.0, PI, 0.0), 10.0);
    k.cyl(0.011, 0.011, 0.015, 8.0, 0.018, 0.012, -0.19, rw::COMPOSITE, r3(PI / 2.0, 0.0, 0.0));
    k.cyl(0.008, 0.008, 0.015, 8.0, 0.036, -0.01, -0.19, rw::COMPOSITE, r3(PI / 2.0, 0.0, 0.0));
    k.glow_box(0.005, 0.005, 0.004, 0.018, 0.012, -0.198, no());
    k.glow_box(0.004, 0.004, 0.004, 0.036, -0.01, -0.198, no());
    k.bx(0.006, 0.006, 0.3, -0.04, 0.12, 0.2, rw::COMPOSITE, r3(-0.6, 0.0, 0.0));
    k.bx(0.005, 0.005, 0.22, -0.055, 0.1, 0.18, rw::COMPOSITE, r3(-0.75, 0.0, 0.0));
    for i in 0..4 {
        k.bx(0.002, 0.03, 0.006, -0.081, -0.01, 0.0 + i as f64 * 0.012, rw::GLYPH, no());
    }
    k.strip([0.05, 0.035, -0.17], [0.075, 0.045, 0.1], 0.006, 0.006);
    k.scale_all(1.2, 1.2, 1.2);
    k
}

fn thigh_kit(s: f64) -> RwKit {
    let mut k = RwKit::new();
    let l = SD::THIGH;
    k.bx(0.055, l, 0.06, 0.0, l / 2.0, -0.015, rw::COMPOSITE, no());
    k.taper(0.14, 0.06, 0.1, 0.045, l * 0.84, 0.0, 0.04, 0.05, rw::CERAMIC, no(), 0.0, -0.01);
    k.taper(0.1, 0.03, 0.08, 0.02, l * 0.5, s * 0.03, 0.08, 0.085, rw::CERAMIC2, no(), 0.0, -0.005);
    k.cyl(0.018, 0.018, l * 0.6, 6.0, 0.0, l * 0.45, -0.07, rw::METAL, no());
    k.cyl(0.028, 0.028, l * 0.25, 6.0, 0.0, l * 0.25, -0.07, rw::JOINT, no());
    k.sphere(0.06, 0.0, l, 0.0, rw::JOINT, 1.0, 1.0, 1.0, 8.0, 6.0);
    k.bx(0.08, 0.06, 0.03, 0.0, l, 0.055, rw::CERAMIC2, no());
    k.strip([s * 0.055, 0.08, 0.072], [s * 0.045, l * 0.8, 0.065], 0.008, 0.006);
    k
}

fn shin_kit() -> RwKit {
    let mut k = RwKit::new();
    let l = SD::SHIN;
    k.bx(0.045, l, 0.055, 0.0, l / 2.0, 0.0, rw::COMPOSITE2, no());
    k.taper(0.085, 0.04, 0.06, 0.03, l * 0.75, 0.0, 0.06, 0.04, rw::CERAMIC2, no(), 0.0, 0.0);
    k.bx(0.05, l * 0.4, 0.05, 0.0, l * 0.35, -0.05, rw::COMPOSITE, no());
    k.bx(0.07, 0.12, 0.03, 0.0, l * 0.55, 0.055, rw::CERAMIC_DIRT, no());
    k.cyl(0.04, 0.04, 0.09, 8.0, 0.0, l, 0.0, rw::JOINT, r3(0.0, 0.0, PI / 2.0));
    k
}

/// `META_L`: `Math.hypot(STRIDER.HOCK_UP, STRIDER.HOCK_BACK)`
pub fn meta_l() -> f64 {
    m::hypot2(SD::HOCK_UP, SD::HOCK_BACK)
}

fn meta_kit() -> RwKit {
    let mut k = RwKit::new();
    let l = meta_l();
    k.bx(0.035, l, 0.06, 0.0, l / 2.0, 0.0, rw::COMPOSITE, no());
    k.bx(0.04, l * 0.7, 0.02, 0.0, l * 0.45, 0.035, rw::CERAMIC2, no());
    k
}

fn foot_kit() -> RwKit {
    let mut k = RwKit::new();
    k.bx(0.12, 0.045, 0.11, 0.0, 0.022, -0.02, rw::COMPOSITE2, no());
    k.bx(0.1, 0.02, 0.09, 0.0, 0.055, -0.02, rw::CERAMIC_DIRT, no());
    for s in [-1.0, 1.0] {
        k.bx(0.035, 0.035, 0.15, s * 0.035, 0.018, -0.13, rw::COMPOSITE, r3(0.12, s * 0.12, 0.0));
    }
    k.bx(0.03, 0.03, 0.09, 0.0, 0.02, 0.07, rw::COMPOSITE, r3(-0.2, 0.0, 0.0));
    k
}

fn upper_arm_kit() -> RwKit {
    let mut k = RwKit::new();
    let l = 0.36;
    k.bx(0.045, l, 0.045, 0.0, l / 2.0, 0.0, rw::COMPOSITE, no());
    k.taper(0.075, 0.07, 0.06, 0.06, l * 0.7, 0.0, 0.03, 0.005, rw::CERAMIC, no(), 0.0, 0.0);
    k.sphere(0.04, 0.0, l, 0.0, rw::JOINT, 1.0, 1.0, 1.0, 8.0, 6.0);
    k
}

fn fore_arm_kit() -> RwKit {
    let mut k = RwKit::new();
    let l = 0.38;
    k.bx(0.04, l, 0.045, 0.0, l / 2.0, 0.0, rw::COMPOSITE2, no());
    k.bx(0.055, l * 0.6, 0.02, 0.0, l * 0.45, 0.03, rw::CERAMIC2, no());
    k.bx(0.055, 0.08, 0.06, 0.0, l + 0.02, 0.0, rw::COMPOSITE, no());
    k.bx(0.012, 0.06, 0.012, 0.02, l + 0.08, -0.02, rw::JOINT, no());
    k.bx(0.012, 0.06, 0.012, -0.02, l + 0.08, -0.02, rw::JOINT, no());
    k
}

fn xm7_kit() -> RwKit {
    let mut k = RwKit::new();
    k.bx(0.055, 0.075, 0.34, 0.0, 0.03, -0.1, rw::COYOTE, no());
    k.bx(0.05, 0.06, 0.3, 0.0, 0.035, -0.42, rw::COYOTE, no());
    for i in 0..5 {
        k.bx(0.052, 0.012, 0.02, 0.0, 0.035, -0.31 - i as f64 * 0.05, rw::FDE, no());
    }
    k.cyl(0.012, 0.012, 0.06, 8.0, 0.0, 0.035, -0.6, rw::BLACK, r3(PI / 2.0, 0.0, 0.0));
    k.cyl(0.021, 0.021, 0.16, 8.0, 0.0, 0.035, -0.7, rw::BLACK, r3(PI / 2.0, 0.0, 0.0));
    k.bx(0.028, 0.14, 0.07, 0.0, -0.065, -0.08, rw::BLACK, r3(0.18, 0.0, 0.0));
    k.bx(0.03, 0.09, 0.035, 0.0, -0.04, 0.015, rw::BLACK, r3(-0.3, 0.0, 0.0));
    k.bx(0.045, 0.07, 0.22, 0.0, 0.02, 0.2, rw::COYOTE, no());
    k.bx(0.046, 0.08, 0.02, 0.0, 0.01, 0.315, rw::BLACK, no());
    k.bx(0.05, 0.055, 0.15, 0.0, 0.1, -0.12, rw::BLACK, no());
    k.cyl(0.02, 0.02, 0.02, 8.0, 0.0, 0.1, -0.2, rw::BLACK, r3(PI / 2.0, 0.0, 0.0));
    k.bx(0.05, 0.03, 0.06, 0.04, 0.06, -0.36, rw::CERAMIC, r3(0.0, 0.0, -0.5));
    k.glow_box(0.012, 0.012, 0.004, 0.055, 0.075, -0.39, no());
    k.glow_box(0.004, 0.02, 0.14, 0.024, 0.03, 0.2, no());
    k.bx(0.003, 0.03, 0.06, -0.029, 0.03, -0.1, rw::CERAMIC, no());
    k
}

fn coil_kit() -> RwKit {
    let mut k = RwKit::new();
    k.bx(0.065, 0.09, 0.4, 0.0, 0.035, -0.08, rw::CERAMIC, no());
    k.bx(0.04, 0.05, 0.38, 0.0, 0.04, -0.46, rw::COMPOSITE, no());
    for i in 0..5 {
        let z = -0.34 - i as f64 * 0.075;
        k.cyl(0.035, 0.035, 0.03, 10.0, 0.0, 0.04, z, rw::COMPOSITE2, r3(PI / 2.0, 0.0, 0.0));
        k.glow_box(0.072, 0.006, 0.006, 0.0, 0.04, z, no());
    }
    k.bx(0.03, 0.03, 0.06, 0.0, 0.04, -0.72, rw::CERAMIC2, no());
    k.glow_box(0.014, 0.014, 0.004, 0.0, 0.04, -0.752, no());
    k.bx(0.03, 0.08, 0.04, 0.0, -0.04, 0.015, rw::COMPOSITE, r3(-0.25, 0.0, 0.0));
    k.bx(0.04, 0.12, 0.08, 0.0, -0.06, -0.12, rw::COMPOSITE2, no());
    k.bx(0.045, 0.06, 0.16, 0.0, 0.02, 0.2, rw::COMPOSITE, no());
    k.strip([0.034, 0.07, 0.05], [0.034, 0.07, -0.25], 0.006, 0.006);
    k
}

/// The STRIDER's weapon (`opt.weapon`): the seized XM7 (default) or the RW coil carbine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StriderWeapon {
    Xm7,
    Coil,
}

/// The parts (`parts`): each a group holding `<name>Body` and `<name>Glow`.
#[derive(Clone, Debug)]
pub struct StriderParts {
    pub pelvis: ObjId,
    pub torso: ObjId,
    pub head: ObjId,
    pub thigh: [ObjId; 2],
    pub shin: [ObjId; 2],
    pub meta: [ObjId; 2],
    pub foot: [ObjId; 2],
    pub upper: [ObjId; 2],
    pub fore: [ObjId; 2],
    pub gun: ObjId,
}

/// One leg of `S.pose()` (world space): hip, knee, hock, toe, the foot's forward and normal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LegJoints {
    pub hip: [f64; 3],
    pub knee: [f64; 3],
    pub hock: [f64; 3],
    pub toe: [f64; 3],
    pub foot_f: [f64; 3],
    pub n: [f64; 3],
}

/// One arm of `S.pose()`: shoulder, elbow, hand.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArmJoints {
    pub sh: [f64; 3],
    pub elbow: [f64; 3],
    pub hand: [f64; 3],
}

/// What `update(S, dt, time)` reads: `S.pose()` (the program fills it from `ngc_war`'s `Strider::pose()`: `basis.f/u`,
/// `torso.f/u`, `gun.f/u` with `gun_pos`, the joints) and the flags.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StriderLook {
    pub ground: f64,
    pub pelvis: [f64; 3],
    pub basis_f: [f64; 3],
    pub basis_u: [f64; 3],
    pub torso_f: [f64; 3],
    pub torso_u: [f64; 3],
    pub head: [f64; 3],
    pub legs: [LegJoints; 2],
    pub arms: [ArmJoints; 2],
    pub gun_pos: [f64; 3],
    pub gun_f: [f64; 3],
    pub gun_u: [f64; 3],
    /// `S.up` (standing or walking), `S.headYaw`, `S.headPitch`
    pub up: bool,
    pub head_yaw: f64,
    pub head_pitch: f64,
    /// `S.armed`, `S.hp.weapon`
    pub armed: bool,
    pub hp_weapon: f64,
    /// `S.c`: the centre of mass (the shadow under it)
    pub c: [f64; 3],
    pub alive: bool,
    /// `S.dmgTaken`, `S.glitch.gyro`, `S.glitch.arms`, `S.id`: the seams flicker
    pub dmg_taken: f64,
    pub glitch_gyro: f64,
    pub glitch_arms: f64,
    pub id: f64,
}

/// `buildStrider({ weapon, tag })`'s result.
pub struct StriderModel {
    pub model: Model,
    pub parts: StriderParts,
    pub shadow: ObjId,
    /// the meshes drawn with the glow material (`setLit` swaps them to `glowDim`)
    pub glows: Vec<ObjId>,
    pub lit: bool,
    /// the tag's stencil canvas (`stencilTex(tag, { w: 128, h: 48, color: '#1a1d20', font: 'bold 30px monospace',
    /// bars: false })`)
    pub tag: Option<String>,
}

fn glows_of(md: &Model, glow: &str) -> Vec<ObjId> {
    md.graph
        .subtree(md.root)
        .into_iter()
        .filter(|o| md.scene.meshes.get(o).is_some_and(|p| p.material == glow))
        .collect()
}

/// `buildStrider({ weapon, tag })`
pub fn build_strider(weapon: StriderWeapon, tag: Option<&str>) -> StriderModel {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "strider".into();
    let body = rw_mat(&mut md, "body");
    let glow = rw_mat(&mut md, "glow");
    rw_mat(&mut md, "glowDim");
    let shadow_m = rw_mat(&mut md, "shadow");
    let b = |md: &mut Model, k: RwKit, n: &str| k.build(md, g, &body, &glow, n);
    let pelvis = b(&mut md, pelvis_kit(), "pelvis");
    let torso = b(&mut md, torso_kit(), "torso");
    let head = b(&mut md, head_kit(), "head");
    let thigh = [b(&mut md, thigh_kit(1.0), "thighL"), b(&mut md, thigh_kit(-1.0), "thighR")];
    let shin = [b(&mut md, shin_kit(), "shin"), b(&mut md, shin_kit(), "shin")];
    let meta = [b(&mut md, meta_kit(), "meta"), b(&mut md, meta_kit(), "meta")];
    let foot = [b(&mut md, foot_kit(), "foot"), b(&mut md, foot_kit(), "foot")];
    let upper = [b(&mut md, upper_arm_kit(), "upperArm"), b(&mut md, upper_arm_kit(), "upperArm")];
    let fore = [b(&mut md, fore_arm_kit(), "foreArm"), b(&mut md, fore_arm_kit(), "foreArm")];
    let gun = match weapon {
        StriderWeapon::Coil => b(&mut md, coil_kit(), "coil"),
        StriderWeapon::Xm7 => b(&mut md, xm7_kit(), "xm7"),
    };
    let tag_name = tag.map(|t| {
        let o = StencilOpts {
            w: 128,
            h: 48,
            color: "#1a1d20",
            font: "bold 30px monospace",
            bars: false,
            ..StencilOpts::default()
        };
        let name = stencil_name(t, o.w, o.h);
        let d = decal(&mut md, torso, "strider.tag", &name, 0.16, 0.06, 0.0, 0.55, 0.235, [0.0, 0.0, 0.0], 0.9);
        let mut e = md.graph[d].rotation();
        e.y = 0.0;
        md.graph[d].set_rotation(e);
        name
    });
    let mut cg = circle_geometry(0.42, 16.0, 0.0, PI * 2.0);
    cg.rotate_x(-PI / 2.0);
    let shadow = md.add_mesh(g, "", cg, &shadow_m);
    md.scene.meshes.get_mut(&shadow).unwrap().render_order = -1.0;
    let glows = glows_of(&md, &glow);
    StriderModel {
        model: md,
        parts: StriderParts { pelvis, torso, head, thigh, shin, meta, foot, upper, fore, gun },
        shadow,
        glows,
        lit: true,
        tag: tag_name,
    }
}

impl StriderModel {
    /// `setLit(on)`: the seams lit (`glow`) or dim (`glowDim`).
    pub fn set_lit(&mut self, on: bool) {
        if self.lit == on {
            return;
        }
        self.lit = on;
        let k = rw_mat(&mut self.model, if on { "glow" } else { "glowDim" });
        for g in &self.glows {
            self.model.scene.meshes.get_mut(g).unwrap().material = k.clone();
        }
    }

    /// `update(S, dt, time)`
    pub fn update(&mut self, s: &StriderLook, _dt: f64, time: f64) {
        let md = &mut self.model;
        let p = &self.parts;
        place_basis(md, p.pelvis, s.pelvis, s.basis_f, s.basis_u);
        place_basis(md, p.torso, s.pelvis, s.torso_f, s.torso_u);
        if s.up {
            let cy = m::cos(s.head_pitch);
            place_basis(
                md,
                p.head,
                s.head,
                [-m::sin(s.head_yaw) * cy, m::sin(s.head_pitch), -m::cos(s.head_yaw) * cy],
                [0.0, 1.0, 0.0],
            );
        } else {
            place_basis(md, p.head, s.head, s.torso_f, s.torso_u);
        }
        for i in 0..2 {
            let l = &s.legs[i];
            place_seg(md, p.thigh[i], l.hip, l.knee, s.basis_f, None);
            place_seg(md, p.shin[i], l.knee, l.hock, s.basis_f, None);
            place_seg(md, p.meta[i], l.hock, l.toe, l.foot_f, Some(meta_l()));
            place_basis(md, p.foot[i], l.toe, l.foot_f, l.n);
            let a = &s.arms[i];
            place_seg(md, p.upper[i], a.sh, a.elbow, s.torso_f, None);
            place_seg(md, p.fore[i], a.elbow, a.hand, s.gun_f, None);
        }
        place_basis(md, p.gun, s.gun_pos, s.gun_f, s.gun_u);
        md.graph[p.gun].visible = s.armed || s.hp_weapon > 0.0;
        md.graph[self.shadow].position = Vector3::new(s.c[0], s.ground + 0.02, s.c[2]);
        if !s.alive {
            self.set_lit(false);
        } else if s.dmg_taken > 20.0 || s.glitch_gyro > 0.0 || s.glitch_arms > 0.0 {
            self.set_lit(m::sin(time * 37.0 + s.id) > -0.6 || m::sin(time * 5.3) > 0.2);
        } else {
            self.set_lit(true);
        }
    }
}

// ============================================================================================ RW-7 hover tank

/// hovertank.js `RW7`: what the model reads.
pub mod rw7 {
    pub const L: f64 = 7.8;
    pub const W: f64 = 3.9;
    pub const SKIRT_Y: f64 = -0.55;
    pub const CELLS: [[f64; 2]; 4] = [[-0.95, 1.9], [0.95, 1.9], [-0.95, -1.9], [0.95, -1.9]];
}

fn hull_kit() -> RwKit {
    let mut k = RwKit::new();
    let (l, w, hem) = (rw7::L, rw7::W, rw7::SKIRT_Y);
    let (hl, hw) = (l / 2.0, w / 2.0);
    let plan = |s: f64, nose: f64| -> Vec<[f64; 2]> {
        vec![
            [-hw * s, hl * s],
            [hw * s, hl * s],
            [hw * s, -hl * 0.55],
            [hw * 0.62 * s, -hl * s * nose],
            [-hw * 0.62 * s, -hl * s * nose],
            [-hw * s, -hl * 0.55],
        ]
    };
    k.prism(&plan(0.97, 1.0), hem, 0.3, rw::COMPOSITE, 1.03, None);
    let fingers = 34.0;
    for i in 0..34 {
        let z = -hl * 0.5 + (i as f64 + 0.5) * (l * 0.74) / fingers;
        for s in [-1.0, 1.0] {
            let c = if i % 2 != 0 { rw::COMPOSITE2 } else { rw::COMPOSITE };
            k.bx(
                0.06,
                0.26,
                l * 0.74 / fingers - 0.04,
                s * (hw * 0.97 + 0.02),
                hem + 0.15,
                z,
                c,
                r3(0.0, 0.0, s * 0.2),
            );
        }
    }
    k.prism(&plan(0.95, 1.0), hem + 0.3, 0.06, rw::CERAMIC_DIRT, 1.0, None);
    k.prism(&plan(0.93, 1.0), hem + 0.36, 0.42, rw::COMPOSITE2, 0.97, None);
    k.prism(&plan(1.0, 0.98), hem + 0.78, 0.5, rw::CERAMIC, 0.86, None);
    k.prism(&plan(0.86, 0.95), hem + 1.28, 0.05, rw::CERAMIC2, 0.98, None);
    k.bx(w * 0.62, 0.06, 1.4, 0.0, hem + 1.05, -hl + 0.62, rw::CERAMIC2, r3(-0.42, 0.0, 0.0));
    k.bx(w * 0.5, 0.09, 0.08, 0.0, hem + 0.95, -hl + 0.12, rw::LENS_DARK, r3(-0.42, 0.0, 0.0));
    for x in [-0.6, 0.1, 0.45] {
        k.glow_box(0.06, 0.03, 0.02, x, hem + 0.95, -hl + 0.07, no());
    }
    for s in [-1.0, 1.0] {
        k.strip([s * (hw - 0.02), hem + 0.8, -hl * 0.5], [s * (hw - 0.02), hem + 0.8, hl - 0.2], 0.02, 0.006);
        k.bx(0.04, 0.2, l * 0.6, s * (hw * 0.95), hem + 1.0, 0.6, rw::CERAMIC2, r3(0.0, 0.0, s * 0.5));
    }
    k.bx(w * 0.8, 0.4, 0.06, 0.0, hem + 0.95, hl + 0.01, rw::COMPOSITE2, no());
    for s in [-1.0, 1.0] {
        k.glow_box(0.5, 0.05, 0.02, s * 0.9, hem + 1.05, hl + 0.04, no());
    }
    let deck = hem + 1.33;
    for [xx, zz] in rw7::CELLS {
        k.cyl(0.84, 0.84, 0.06, 20.0, xx, deck, zz, rw::COMPOSITE, no());
        k.cyl(0.9, 0.9, 0.03, 20.0, xx, deck + 0.025, zz, rw::CERAMIC2, no());
        for gi in -3..=3 {
            k.bx(1.5, 0.025, 0.04, xx, deck + 0.05, zz + gi as f64 * 0.21, rw::COMPOSITE2, no());
        }
        let mut t = torus_geometry(0.86, 0.022, 4.0, 24.0, PI * 2.0);
        t.rotate_x(PI / 2.0);
        k.seam(t, Some(&mat(xx, deck + 0.045, zz, None)));
    }
    for i in 0..9 {
        let fi = i as f64;
        k.bx(
            0.02 + (i % 3) as f64 * 0.015,
            0.12,
            0.01,
            -1.3 + fi * 0.05,
            hem + 1.08,
            -hl + 0.95,
            rw::GLYPH,
            r3(-0.42, 0.0, 0.0),
        );
    }
    k
}

fn turret_kit() -> RwKit {
    let mut k = RwKit::new();
    let plan = |s: f64| -> Vec<[f64; 2]> {
        vec![
            [-1.05 * s, 1.5 * s],
            [1.05 * s, 1.5 * s],
            [1.15 * s, -0.2],
            [0.45 * s, -1.65 * s],
            [-0.45 * s, -1.65 * s],
            [-1.15 * s, -0.2],
        ]
    };
    k.prism(&plan(1.0), 0.0, 0.22, rw::COMPOSITE2, 0.98, None);
    k.prism(&plan(0.98), 0.22, 0.24, rw::CERAMIC, 0.82, None);
    k.prism(&plan(0.8), 0.46, 0.04, rw::CERAMIC2, 0.97, None);
    k.bx(1.5, 0.32, 0.8, 0.0, 0.2, 1.75, rw::COMPOSITE2, no());
    for i in 0..4 {
        k.glow_box(0.03, 0.16, 0.02, -0.45 + i as f64 * 0.3, 0.2, 2.16, no());
    }
    k.bx(0.12, 0.62, 0.12, 0.75, 0.75, 0.55, rw::COMPOSITE, no());
    k.strip([-1.1, 0.33, -0.25], [-0.5, 0.33, -1.55], 0.018, 0.006);
    k.strip([1.1, 0.33, -0.25], [0.5, 0.33, -1.55], 0.018, 0.006);
    for i in 0..6 {
        k.bx(0.02 + (i % 2) as f64 * 0.02, 0.14, 0.01, -1.14, 0.3, 0.2 + i as f64 * 0.07, rw::GLYPH, no());
    }
    k
}

fn gun_kit() -> RwKit {
    let mut k = RwKit::new();
    let l = 5.2;
    k.bx(0.56, 0.34, 0.8, 0.0, 0.0, -0.1, rw::COMPOSITE2, no());
    for s in [-1.0, 1.0] {
        k.bx(0.08, 0.18, l - 0.6, s * 0.11, 0.0, -0.5 - (l - 0.6) / 2.0, rw::COMPOSITE, no());
    }
    k.bx(0.14, 0.06, l - 0.8, 0.0, 0.11, -0.5 - (l - 0.8) / 2.0, rw::CERAMIC2, no());
    for i in 0..7 {
        let z = -0.95 - i as f64 * 0.6;
        k.bx(0.38, 0.32, 0.1, 0.0, 0.0, z, if i > 4 { rw::COMPOSITE } else { rw::COMPOSITE2 }, no());
        k.glow_box(0.4, 0.025, 0.035, 0.0, 0.165, z, no());
    }
    k.bx(0.32, 0.26, 0.28, 0.0, 0.0, -l + 0.1, rw::CERAMIC, no());
    k.glow_box(0.12, 0.06, 0.02, 0.0, 0.0, -l - 0.05, no());
    k
}

fn fan_kit() -> RwKit {
    let mut k = RwKit::new();
    k.cyl(0.18, 0.18, 0.16, 10.0, 0.0, 0.0, 0.0, rw::JOINT, no());
    for i in 0..9 {
        let a = i as f64 / 9.0 * PI * 2.0;
        k.bx(0.62, 0.02, 0.16, m::cos(a) * 0.48, 0.0, m::sin(a) * 0.48, rw::COMPOSITE, r3(0.4, -a, 0.0));
    }
    k
}

fn sensor_head_kit() -> RwKit {
    let mut k = RwKit::new();
    k.taper(0.42, 0.3, 0.3, 0.2, 0.26, 0.0, 0.0, 0.0, rw::CERAMIC, r3(-PI / 2.0, 0.0, 0.0), 0.0, 0.0);
    k.bx(0.3, 0.12, 0.04, 0.0, 0.0, -0.27, rw::LENS_DARK, no());
    k.glow_disc(0.04, -0.08, 0.0, -0.295, r3(0.0, PI, 0.0), 10.0);
    k.glow_box(0.02, 0.02, 0.01, 0.06, 0.02, -0.293, no());
    k.bx(0.02, 0.4, 0.02, 0.15, 0.25, 0.1, rw::COMPOSITE, no());
    k
}

fn pd_kit() -> RwKit {
    let mut k = RwKit::new();
    k.sphere(0.28, 0.0, 0.12, 0.0, rw::CERAMIC2, 1.0, 0.7, 1.0, 10.0, 6.0);
    k.bx(0.08, 0.08, 0.6, 0.0, 0.18, -0.35, rw::COMPOSITE, no());
    k.bx(0.18, 0.12, 0.18, 0.0, 0.18, 0.05, rw::COMPOSITE2, no());
    k.glow_box(0.04, 0.04, 0.01, 0.0, 0.18, -0.66, no());
    k
}

/// What the hover tank's `update(T, dt, time, groundY)` reads (the program fills it from `ngc_war`'s `HoverTank`:
/// `p`, `q`, `turret_yaw`, `gun_pitch`, `fan`, `alive`, its yaw).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HoverLook {
    pub p: [f64; 3],
    /// the attitude quaternion [x, y, z, w]
    pub q: [f64; 4],
    pub turret_yaw: f64,
    pub gun_pitch: f64,
    /// the four lift fans' spool (0..1)
    pub fan: [f64; 4],
    pub alive: bool,
    /// `T.yaw` (the shadow's heading)
    pub yaw: f64,
}

/// `buildHoverTank({ tag })`'s result. `shadow` is a model of its own (the JS returns it as a separate group).
pub struct HoverTankModel {
    pub model: Model,
    pub shadow: Model,
    pub hull: ObjId,
    pub turret: ObjId,
    pub gun: ObjId,
    pub head: ObjId,
    pub pd: ObjId,
    pub fans: [ObjId; 4],
    pub under: [ObjId; 4],
    pub glow_mat: String,
    pub glows: Vec<ObjId>,
    pub spin: [f64; 4],
    pub head_a: f64,
    /// the tag's stencil canvas (`stencilTex(tag, { w: 256, h: 64, color: '#1a1d20', font: 'bold 44px monospace' })`)
    pub tag: Option<String>,
}

/// `buildHoverTank({ tag })`
pub fn build_hover_tank(tag: Option<&str>) -> HoverTankModel {
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "rw7".into();
    let body = rw_mat(&mut md, "body");
    let glow = rw_mat(&mut md, "glow");
    rw_mat(&mut md, "glowDim");
    let hull = hull_kit().build(&mut md, g, &body, &glow, "rw7hull");
    let turret = turret_kit().build(&mut md, g, &body, &glow, "rw7turret");
    md.graph[turret].position = Vector3::new(-0.25, rw7::SKIRT_Y + 1.33, -0.2);
    let gun = gun_kit().build(&mut md, turret, &body, &glow, "rw7gun");
    md.graph[gun].position = Vector3::new(0.0, 0.3, -0.9);
    let head = sensor_head_kit().build(&mut md, turret, &body, &glow, "rw7sensor");
    md.graph[head].position = Vector3::new(0.75, 1.25, 0.55);
    let pd = pd_kit().build(&mut md, g, &body, &glow, "rw7pd");
    md.graph[pd].position = Vector3::new(1.15, rw7::SKIRT_Y + 1.33, 2.9);
    let mut fans = [g; 4];
    for (i, [x, z]) in rw7::CELLS.into_iter().enumerate() {
        let f = fan_kit().build(&mut md, g, &body, &glow, "rw7fan");
        md.graph[f].position = Vector3::new(x, rw7::SKIRT_Y + 1.2, z);
        fans[i] = f;
    }
    let glow_mat = md.add_material(ngc_geo::Material {
        kind: ngc_geo::MaterialKind::Basic,
        color: ngc_core::three::Color::from_hex(0x9fe8ff as f64),
        transparent: true,
        opacity: 0.0,
        depth_write: false,
        blending: ngc_geo::Blending::Additive,
        ..ngc_geo::Material::default()
    });
    let mut under = [g; 4];
    for (i, [x, z]) in rw7::CELLS.into_iter().enumerate() {
        let mut cg = circle_geometry(1.0, 16.0, 0.0, PI * 2.0);
        cg.rotate_x(PI / 2.0);
        let u = md.add_mesh(g, "", cg, &glow_mat);
        md.graph[u].position = Vector3::new(x, rw7::SKIRT_Y + 0.02, z);
        under[i] = u;
    }
    let tag_name = tag.map(|t| {
        let name = stencil_name(t, 256, 64);
        decal(&mut md, hull, "rw7.tag", &name, 1.0, 0.25, -1.73, 0.62, 1.2, [0.0, -PI / 2.0, 0.0], 0.9);
        name
    });
    let mut sh = Model::new();
    let sm = rw_mat(&mut sh, "shadow");
    let mut pg = plane_geometry(rw7::W * 1.2, rw7::L * 1.15, 1.0, 1.0);
    pg.rotate_x(-PI / 2.0);
    let s0 = sh.root;
    let sm_id = sh.add_mesh(s0, "", pg, &sm);
    sh.scene.meshes.get_mut(&sm_id).unwrap().render_order = -1.0;
    let glows = glows_of(&md, &glow);
    HoverTankModel {
        model: md,
        shadow: sh,
        hull,
        turret,
        gun,
        head,
        pd,
        fans,
        under,
        glow_mat,
        glows,
        spin: [0.0; 4],
        head_a: 0.0,
        tag: tag_name,
    }
}

impl HoverTankModel {
    /// `update(T, dt, time, groundY)`
    pub fn update(&mut self, t: &HoverLook, dt: f64, _time: f64, ground_y: Option<f64>) {
        let md = &mut self.model;
        let root = md.root;
        md.graph[root].position = Vector3::new(t.p[0], t.p[1], t.p[2]);
        md.graph[root].set_quaternion(Quaternion::new(t.q[0], t.q[1], t.q[2], t.q[3]));
        rot(md, self.turret, |e| e.y = t.turret_yaw);
        rot(md, self.gun, |e| e.x = t.gun_pitch);
        for i in 0..4 {
            self.spin[i] += t.fan[i] * 70.0 * dt * (if i % 2 != 0 { 1.0 } else { -1.0 });
            let s = self.spin[i];
            rot(md, self.fans[i], |e| e.y = s);
        }
        self.head_a += dt * 1.7;
        let ha = self.head_a;
        rot(md, self.head, |e| e.y = m::sin(ha) * 0.9 + 0.0);
        let op = if t.alive { 0.22 * m::min(1.0, (t.fan[0] + t.fan[1] + t.fan[2] + t.fan[3]) / 3.0) } else { 0.0 };
        md.material_mut(&self.glow_mat).unwrap().opacity = op;
        if let Some(gy) = ground_y {
            let sr = self.shadow.root;
            self.shadow.graph[sr].position = Vector3::new(t.p[0], gy + 0.04, t.p[2]);
            let mut e = self.shadow.graph[sr].rotation();
            e.y = t.yaw;
            self.shadow.graph[sr].set_rotation(e);
        }
        let k = rw_mat(md, if t.alive { "glow" } else { "glowDim" });
        for g in &self.glows {
            md.scene.meshes.get_mut(g).unwrap().material = k.clone();
        }
    }
}

// ============================================================================================ seized MBTs

/// mbt.js `MBT[type]`: what the model reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MbtDims {
    pub hull_l: f64,
    pub w: f64,
    pub clearance: f64,
    pub track_w: f64,
    pub gauge: f64,
    pub contact_l: f64,
    pub wheels: usize,
    pub wheel_r: f64,
    pub turret_ring: [f64; 2],
    pub gun_l: f64,
    pub gun_y: f64,
    pub gun_z: f64,
}

/// The two seized MBTs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MbtType {
    M1a2,
    T90m,
}

impl MbtType {
    pub fn name(self) -> &'static str {
        match self {
            MbtType::M1a2 => "m1a2",
            MbtType::T90m => "t90m",
        }
    }
    /// `MBT[type]`
    pub fn dims(self) -> MbtDims {
        match self {
            MbtType::M1a2 => MbtDims {
                hull_l: 7.93,
                w: 3.66,
                clearance: 0.48,
                track_w: 0.635,
                gauge: 3.0,
                contact_l: 4.6,
                wheels: 7,
                wheel_r: 0.32,
                turret_ring: [0.0, 0.35],
                gun_l: 4.25,
                gun_y: 2.05,
                gun_z: -1.9,
            },
            MbtType::T90m => MbtDims {
                hull_l: 6.86,
                w: 3.78,
                clearance: 0.49,
                track_w: 0.58,
                gauge: 2.79,
                contact_l: 4.27,
                wheels: 6,
                wheel_r: 0.375,
                turret_ring: [0.0, 0.1],
                gun_l: 4.85,
                gun_y: 1.82,
                gun_z: -1.45,
            },
        }
    }
    /// the deck height the turret ring sits on
    pub fn deck(self) -> f64 {
        if self == MbtType::M1a2 { 1.62 } else { 1.42 }
    }
}

/// `LOOK[type]`: the paint.
#[derive(Clone, Copy, Debug)]
struct Look {
    base: u32,
    base2: u32,
    dirt: u32,
    dark: u32,
    metal: u32,
    rubber: u32,
    track: u32,
}

fn look(t: MbtType) -> Look {
    match t {
        MbtType::M1a2 => Look {
            base: 0xb4a07a,
            base2: 0xa38f6b,
            dirt: 0x8a7a5d,
            dark: 0x3e3a33,
            metal: 0x5c5850,
            rubber: 0x1f1f1d,
            track: 0x37352f,
        },
        MbtType::T90m => Look {
            base: 0x6a7550,
            base2: 0x5d6746,
            dirt: 0x7a7459,
            dark: 0x30342a,
            metal: 0x4d5048,
            rubber: 0x1c1d1a,
            track: 0x34332d,
        },
    }
}

struct Gear {
    x: f64,
    wz: Vec<f64>,
    zf: f64,
    zr: f64,
    y_top: f64,
}

fn running_gear(k: &mut RwKit, p: &MbtDims, l: &Look, s: f64) -> Gear {
    let x = s * (p.gauge / 2.0);
    let tw = p.track_w;
    let hl = p.contact_l / 2.0;
    let r = p.wheel_r;
    let wz: Vec<f64> =
        (0..p.wheels).map(|i| -hl + r * 0.9 + i as f64 * (p.contact_l - r * 1.8) / (p.wheels - 1) as f64).collect();
    let zf = -p.hull_l / 2.0 + 0.25;
    let zr = p.hull_l / 2.0 - 0.3;
    let y_top = r * 2.0 + 0.28;
    k.bx(tw, 0.08, p.contact_l + 0.2, x, 0.04, 0.0, l.track, no());
    k.bx(tw, 0.07, zr - zf - 0.4, x, y_top, (zf + zr) / 2.0, l.track, no());
    let mut end = |z0: f64, y0: f64, z1: f64, y1: f64| {
        let (dz, dy) = (z1 - z0, y1 - y0);
        let ln = m::hypot2(dz, dy);
        k.bx(tw, 0.08, ln, x, (y0 + y1) / 2.0, (z0 + z1) / 2.0, l.track, r3(-m::atan2(dy, dz), 0.0, 0.0));
    };
    end(-hl - 0.05, 0.04, zf - 0.05, y_top - 0.15);
    end(zf - 0.05, y_top - 0.15, zf + 0.25, y_top);
    end(hl + 0.05, 0.04, zr + 0.05, y_top - 0.1);
    end(zr + 0.05, y_top - 0.1, zr - 0.25, y_top);
    for i in 0..18 {
        k.bx(tw + 0.02, 0.03, 0.06, x, 0.085, -hl + i as f64 * p.contact_l / 17.0, l.dark, no());
    }
    Gear { x, wz, zf, zr, y_top }
}

fn wheel_kit(r: f64, w: f64, l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let ax = r3(0.0, 0.0, PI / 2.0);
    k.cyl(r, r, w, 14.0, 0.0, 0.0, 0.0, l.rubber, ax);
    k.cyl(r * 0.8, r * 0.8, w + 0.02, 14.0, 0.0, 0.0, 0.0, l.base2, ax);
    k.cyl(r * 0.25, r * 0.25, w + 0.06, 8.0, 0.0, 0.0, 0.0, l.metal, ax);
    for i in 0..5 {
        let a = i as f64 / 5.0 * PI * 2.0;
        k.bx(w + 0.04, 0.04, r * 0.5, 0.0, m::cos(a) * r * 0.5, m::sin(a) * r * 0.5, l.dark, no());
    }
    k
}

fn sprocket_kit(r: f64, w: f64, l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let ax = r3(0.0, 0.0, PI / 2.0);
    k.cyl(r * 0.85, r * 0.85, w, 12.0, 0.0, 0.0, 0.0, l.metal, ax);
    for i in 0..11 {
        let a = i as f64 / 11.0 * PI * 2.0;
        k.bx(w * 0.8, 0.07, 0.09, 0.0, m::cos(a) * r, m::sin(a) * r, l.dark, r3(a, 0.0, 0.0));
    }
    k.cyl(r * 0.3, r * 0.3, w + 0.08, 8.0, 0.0, 0.0, 0.0, l.base2, ax);
    k
}

fn refit(k: &mut RwKit, x: f64, y: f64, z: f64) {
    k.bx(0.08, 0.3, 0.08, x, y + 0.15, z, rw::COMPOSITE, no());
    k.bx(0.42, 0.24, 0.32, x, y + 0.42, z, rw::CERAMIC, r3(0.0, 0.4, 0.0));
    k.bx(0.3, 0.1, 0.02, x - 0.06, y + 0.42, z - 0.17, rw::LENS_DARK, r3(0.0, 0.4, 0.0));
    k.glow_disc(0.04, x - 0.12, y + 0.42, z - 0.19, r3(0.0, PI + 0.4, 0.0), 10.0);
    k.bx(0.02, 0.02, 0.6, x + 0.1, y + 0.6, z + 0.25, rw::COMPOSITE, r3(-0.5, 0.0, 0.0));
}

fn m1_hull(p: &MbtDims, l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let (hl, deck, belly, hw) = (p.hull_l / 2.0, 1.62, p.clearance, 1.72);
    k.bx(2.2, deck - belly - 0.3, p.hull_l - 1.2, 0.0, belly + (deck - belly - 0.3) / 2.0, 0.2, l.base2, no());
    k.bx(hw * 2.0, 0.32, p.hull_l - 0.6, 0.0, deck - 0.16, 0.25, l.base, no());
    k.bx(hw * 2.0 - 0.1, 0.08, 1.9, 0.0, deck - 0.3, -hl + 0.95, l.base, r3(-0.14, 0.0, 0.0));
    k.bx(2.3, 0.08, 1.15, 0.0, belly + 0.38, -hl + 0.42, l.base2, r3(0.95, 0.0, 0.0));
    k.bx(1.0, 0.18, 0.4, 0.0, deck - 0.1, -hl + 0.5, l.dark, no());
    for x in [-0.25, 0.0, 0.25] {
        k.bx(0.18, 0.06, 0.08, x, deck + 0.0, -hl + 0.33, 0x1d2428, no());
    }
    for i in 0..6 {
        k.bx(2.6, 0.03, 0.08, 0.0, deck + 0.01, hl - 2.2 + i as f64 * 0.32, l.dark, no());
    }
    k.bx(2.7, 0.9, 0.12, 0.0, deck - 0.5, hl - 0.05, l.base2, no());
    k.bx(1.8, 0.5, 0.05, 0.0, deck - 0.45, hl + 0.02, 0x2c2b28, no());
    for s in [-1.0, 1.0] {
        k.bx(0.07, 0.95, p.hull_l - 0.25, s * (p.w / 2.0 - 0.035), deck - 0.58, -0.05, l.base, no());
        for i in 0..7 {
            k.bx(0.075, 0.93, 0.02, s * (p.w / 2.0 - 0.03), deck - 0.58, -hl + 0.6 + i as f64 * 1.05, l.base2, no());
        }
        k.bx(0.076, 0.28, p.hull_l - 0.25, s * (p.w / 2.0 - 0.03), deck - 0.92, -0.05, l.dirt, no());
        k.bx(0.4, 0.08, 1.0, s * 1.35, deck + 0.02, hl - 0.8, l.base2, no());
    }
    for s in [-1.0, 1.0] {
        k.bx(0.18, 0.14, 0.12, s * 1.45, deck - 0.12, -hl + 0.15, l.dark, no());
        k.bx(0.12, 0.12, 0.15, s * 0.8, belly + 0.6, -hl + 0.05, l.metal, no());
    }
    k.glow_box(1.2, 0.05, 0.01, 0.0, deck - 0.22, hl + 0.02, no());
    for i in 0..8 {
        let fi = i as f64;
        k.bx(
            0.025 + (i % 3) as f64 * 0.015,
            0.16,
            0.01,
            0.4 + fi * 0.06,
            deck - 0.4,
            -hl + 0.25,
            rw::GLYPH,
            r3(-0.14, 0.0, 0.0),
        );
    }
    k
}

fn m1_turret(l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let h = 0.82;
    k.prism(
        &[[-1.0, -2.05], [1.0, -2.05], [1.75, -0.85], [1.72, 1.95], [-1.72, 1.95], [-1.75, -0.85]],
        0.0,
        h,
        l.base,
        0.97,
        None,
    );
    k.prism(
        &[[-0.95, -2.0], [0.95, -2.0], [1.65, -0.85], [1.62, 1.88], [-1.62, 1.88], [-1.65, -0.85]],
        h,
        0.04,
        l.base2,
        0.99,
        None,
    );
    k.bx(2.0, 0.62, 0.28, 0.0, h * 0.48, -1.95, l.base2, no());
    k.bx(3.3, 0.05, 0.9, 0.0, h * 0.4, 2.45, l.dark, no());
    k.bx(3.3, 0.5, 0.05, 0.0, h * 0.6, 2.88, l.dark, no());
    for s in [-1.0, 1.0] {
        k.bx(0.05, 0.5, 0.9, s * 1.62, h * 0.6, 2.45, l.dark, no());
    }
    k.bx(1.4, 0.38, 0.6, -0.6, h * 0.62, 2.45, 0x5d5a45, no());
    k.bx(0.9, 0.3, 0.55, 0.8, h * 0.6, 2.45, 0x4f5a3b, no());
    k.bx(0.55, 0.4, 0.8, 0.85, h + 0.2, -1.35, l.base2, no());
    k.bx(0.45, 0.25, 0.04, 0.85, h + 0.22, -1.76, 0x1d2428, no());
    k.cyl(0.08, 0.08, 0.35, 8.0, -0.95, h + 0.17, -1.2, l.metal, no());
    k.bx(0.42, 0.4, 0.42, -0.95, h + 0.52, -1.2, l.base2, no());
    k.bx(0.3, 0.25, 0.03, -0.95, h + 0.52, -1.42, 0x1d2428, no());
    k.cyl(0.45, 0.45, 0.08, 12.0, -0.85, h + 0.04, 0.2, l.base2, no());
    k.bx(0.08, 0.1, 1.0, -0.85, h + 0.35, -0.2, l.dark, no());
    k.cyl(0.5, 0.5, 0.1, 12.0, 0.8, h + 0.05, 0.3, l.base2, no());
    k.bx(0.5, 0.45, 0.55, 0.8, h + 0.4, 0.3, l.base2, no());
    k.bx(0.12, 0.12, 1.4, 0.68, h + 0.55, -0.35, l.dark, no());
    k.bx(0.3, 0.3, 0.3, 1.05, h + 0.45, 0.2, 0x1d2428, no());
    for s in [-1.0, 1.0] {
        for i in 0..6 {
            let (a, b) = ((i % 3) as f64, (i / 3) as f64);
            k.cyl(
                0.045,
                0.045,
                0.25,
                6.0,
                s * (1.6 - a * 0.08),
                h * 0.5 + b * 0.1,
                -1.45 + a * 0.12,
                l.dark,
                r3(-0.6, 0.0, s * 0.4),
            );
        }
    }
    for s in [-1.0, 1.0] {
        k.bx(0.04, 0.4, 0.8, s * 1.76, h * 0.55, 0.9, rw::GLYPH, no());
    }
    refit(&mut k, 0.85, h + 0.62, 0.55);
    for s in [-1.0, 1.0] {
        k.glow_box(0.01, 0.05, 2.0, s * 1.77, h * 0.82, 0.6, no());
    }
    k
}

fn m1_gun(p: &MbtDims, l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let len = p.gun_l;
    k.bx(0.6, 0.5, 0.6, 0.0, 0.0, 0.0, l.base2, no());
    k.cyl(0.17, 0.15, len * 0.6, 12.0, 0.0, 0.0, -len * 0.3 - 0.2, l.base2, r3(PI / 2.0, 0.0, 0.0));
    k.cyl(0.13, 0.12, len * 0.45, 12.0, 0.0, 0.0, -len * 0.78, l.base2, r3(PI / 2.0, 0.0, 0.0));
    k.bx(0.1, 0.08, 0.15, 0.0, 0.13, -len + 0.25, l.dark, no());
    k
}

fn t90_hull(p: &MbtDims, l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let (hl, deck, belly, hw) = (p.hull_l / 2.0, 1.42, p.clearance, 1.7);
    k.bx(2.1, deck - belly - 0.25, p.hull_l - 1.0, 0.0, belly + (deck - belly - 0.25) / 2.0, 0.1, l.base2, no());
    k.bx(hw * 2.0, 0.28, p.hull_l - 0.5, 0.0, deck - 0.14, 0.2, l.base, no());
    k.bx(hw * 2.0 - 0.1, 0.08, 1.7, 0.0, deck - 0.32, -hl + 0.85, l.base, r3(-0.25, 0.0, 0.0));
    for i in 0..6 {
        let fi = i as f64;
        for s in [-1.0, 1.0] {
            k.bx(
                0.48,
                0.1,
                0.28,
                s * (0.3 + fi * 0.22),
                deck - 0.24 - fi * 0.02,
                -hl + 0.55 + fi * 0.12,
                l.base2,
                r3(-0.25, s * 0.5, 0.0),
            );
        }
    }
    k.bx(3.2, 0.06, 0.3, 0.0, deck - 0.05, -hl + 1.75, l.dark, no());
    k.bx(2.3, 0.08, 0.9, 0.0, belly + 0.32, -hl + 0.35, l.base2, r3(0.9, 0.0, 0.0));
    for i in 0..5 {
        k.bx(2.8, 0.03, 0.08, 0.0, deck + 0.01, hl - 1.9 + i as f64 * 0.32, l.dark, no());
    }
    k.bx(2.6, 0.7, 0.1, 0.0, deck - 0.4, hl - 0.05, l.base2, no());
    for s in [-1.0, 1.0] {
        k.bx(0.05, 0.55, p.hull_l - 0.3, s * (p.w / 2.0 - 0.025), deck - 0.4, 0.0, 0x262721, no());
        for i in 0..5 {
            k.bx(0.1, 0.45, 0.42, s * (p.w / 2.0 - 0.02), deck - 0.33, -hl + 0.5 + i as f64 * 0.45, l.base2, no());
        }
        k.bx(0.055, 0.2, p.hull_l - 0.4, s * (p.w / 2.0 - 0.02), deck - 0.6, 0.0, l.dirt, no());
        k.cyl(0.25, 0.25, 0.8, 10.0, s * 0.9, deck + 0.05, hl - 0.25, l.base2, r3(0.0, 0.0, PI / 2.0));
    }
    for s in [-1.0, 1.0] {
        k.bx(0.16, 0.12, 0.12, s * 1.4, deck - 0.1, -hl + 0.2, l.dark, no());
    }
    k.glow_box(1.1, 0.05, 0.01, 0.0, deck - 0.2, hl + 0.01, no());
    for i in 0..8 {
        k.bx(
            0.025 + (i % 3) as f64 * 0.015,
            0.16,
            0.01,
            -1.0 + i as f64 * 0.06,
            deck - 0.4,
            hl + 0.01,
            rw::GLYPH,
            no(),
        );
    }
    k
}

fn t90_turret(l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let h = 0.8;
    k.prism(
        &[[-0.75, -1.5], [0.75, -1.5], [1.5, -0.55], [1.45, 1.3], [-1.45, 1.3], [-1.5, -0.55]],
        0.0,
        h,
        l.base,
        0.9,
        None,
    );
    k.bx(2.6, h * 0.85, 1.4, 0.0, h * 0.43, 2.0, l.base2, no());
    for i in 0..9 {
        k.bx(0.04, h * 0.9, 0.04, -1.4 + i as f64 * 0.35, h * 0.45, 2.85, l.dark, no());
    }
    k.bx(2.9, 0.04, 0.04, 0.0, h * 0.85, 2.85, l.dark, no());
    k.bx(2.9, 0.04, 0.04, 0.0, h * 0.1, 2.85, l.dark, no());
    for s in [-1.0, 1.0] {
        for i in 0..4 {
            let fi = i as f64;
            k.bx(
                0.62,
                h * 0.75,
                0.18,
                s * (0.55 + fi * 0.36),
                h * 0.4,
                -1.55 + fi * 0.22,
                l.base2,
                r3(0.0, s * 0.62, 0.0),
            );
        }
    }
    k.bx(1.0, 0.55, 0.3, 0.0, h * 0.4, -1.45, l.base2, no());
    k.bx(0.45, 0.4, 0.55, -0.8, h + 0.18, -0.9, l.base2, no());
    k.bx(0.36, 0.24, 0.03, -0.8, h + 0.2, -1.18, 0x1d2428, no());
    k.cyl(0.18, 0.2, 0.45, 10.0, 0.75, h + 0.22, -0.45, l.base2, no());
    k.bx(0.3, 0.2, 0.2, 0.75, h + 0.52, -0.5, 0x1d2428, no());
    k.cyl(0.45, 0.45, 0.08, 12.0, 0.55, h + 0.04, 0.3, l.base2, no());
    k.bx(0.35, 0.3, 0.45, 0.55, h + 0.3, 0.45, l.dark, no());
    k.bx(0.09, 0.09, 1.3, 0.55, h + 0.38, -0.25, l.dark, no());
    for s in [-1.0, 1.0] {
        for i in 0..6 {
            let (a, b) = ((i % 3) as f64, (i / 3) as f64);
            k.cyl(
                0.05,
                0.05,
                0.28,
                6.0,
                s * (1.3 + a * 0.1),
                h * 0.75 + b * 0.1,
                -0.5 + a * 0.08,
                l.dark,
                r3(-0.5, 0.0, s * 0.3),
            );
        }
    }
    k.bx(0.04, 0.35, 0.7, -1.47, h * 0.5, 0.6, rw::GLYPH, no());
    refit(&mut k, -0.3, h + 0.04, 0.6);
    for s in [-1.0, 1.0] {
        k.glow_box(0.01, 0.05, 1.5, s * 1.32, h * 0.75, 1.0, no());
    }
    k
}

fn t90_gun(p: &MbtDims, l: &Look) -> RwKit {
    let mut k = RwKit::new();
    let len = p.gun_l;
    k.bx(0.55, 0.45, 0.5, 0.0, 0.0, 0.0, l.base2, no());
    k.cyl(0.16, 0.14, len * 0.55, 12.0, 0.0, 0.0, -len * 0.28 - 0.2, l.base2, r3(PI / 2.0, 0.0, 0.0));
    k.cyl(0.19, 0.19, 0.6, 12.0, 0.0, 0.0, -len * 0.6, l.base2, r3(PI / 2.0, 0.0, 0.0));
    k.cyl(0.12, 0.11, len * 0.35, 12.0, 0.0, 0.0, -len * 0.84, l.base2, r3(PI / 2.0, 0.0, 0.0));
    k
}

/// What the MBT's `update(T, dt, time)` reads (the program fills it from `ngc_sim::MachineParts::Mbt`: `pos`, `yaw`,
/// `pitch`, `roll`, `turret_yaw`, `gun_pitch`, `wheel_spin`, and the machine's `alive`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MbtLook {
    pub p: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    /// `D.wheelSpin`: the tracks' travel (m) left and right
    pub wheel_spin: [f64; 2],
    pub turret_yaw: f64,
    pub gun_pitch: f64,
    pub alive: bool,
}

/// `buildMBT(type, { tag })`'s result.
pub struct MbtModel {
    pub model: Model,
    pub ty: MbtType,
    pub body: ObjId,
    pub hull: ObjId,
    pub turret: ObjId,
    pub gun: ObjId,
    pub wheels: [Vec<ObjId>; 2],
    pub sprockets: [ObjId; 2],
    pub shadow: ObjId,
    pub glows: Vec<ObjId>,
    /// the tags' stencil canvas (`stencilTex(tag, { w: 256, h: 64, color: '#d8f6ff', font: 'bold 42px monospace' })`)
    pub tag: Option<String>,
}

/// `buildMBT(type, { tag })`
pub fn build_mbt(ty: MbtType, tag: Option<&str>) -> MbtModel {
    let p = ty.dims();
    let l = look(ty);
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = ty.name().into();
    let armor = rw_mat(&mut md, "armor");
    let glow = rw_mat(&mut md, "glow");
    rw_mat(&mut md, "glowDim");
    let shadow_m = rw_mat(&mut md, "shadow");
    let mut hull_k = if ty == MbtType::M1a2 { m1_hull(&p, &l) } else { t90_hull(&p, &l) };
    let gear = [running_gear(&mut hull_k, &p, &l, -1.0), running_gear(&mut hull_k, &p, &l, 1.0)];
    for gg in &gear {
        hull_k.cyl(
            p.wheel_r * 0.9,
            p.wheel_r * 0.9,
            p.track_w * 0.7,
            12.0,
            gg.x,
            gg.y_top - 0.3,
            gg.zf + 0.15,
            l.metal,
            r3(0.0, 0.0, PI / 2.0),
        );
        for i in 0..3 {
            hull_k.cyl(
                0.12,
                0.12,
                p.track_w * 0.5,
                8.0,
                gg.x,
                gg.y_top - 0.12,
                -1.6 + i as f64 * 1.6,
                l.metal,
                r3(0.0, 0.0, PI / 2.0),
            );
        }
    }
    let n = ty.name();
    let body = md.add_group(g, "");
    let hull = hull_k.build(&mut md, body, &armor, &glow, &format!("{n}Hull"));
    let deck = ty.deck();
    let tk = if ty == MbtType::M1a2 { m1_turret(&l) } else { t90_turret(&l) };
    let turret = tk.build(&mut md, body, &armor, &glow, &format!("{n}Turret"));
    md.graph[turret].position = Vector3::new(p.turret_ring[0], deck, p.turret_ring[1]);
    let gk = if ty == MbtType::M1a2 { m1_gun(&p, &l) } else { t90_gun(&p, &l) };
    let gun = gk.build(&mut md, turret, &armor, &glow, &format!("{n}Gun"));
    md.graph[gun].position = Vector3::new(0.0, p.gun_y - deck, p.gun_z);
    let mut wheels: [Vec<ObjId>; 2] = [Vec::new(), Vec::new()];
    let mut sprockets = [g; 2];
    for (side, gg) in gear.iter().enumerate() {
        for &z in &gg.wz {
            let w = wheel_kit(p.wheel_r, p.track_w * 0.85, &l).build(&mut md, body, &armor, &glow, "wheel");
            md.graph[w].position = Vector3::new(gg.x, p.wheel_r + 0.02, z);
            wheels[side].push(w);
        }
        let sp = sprocket_kit(p.wheel_r * 1.15, p.track_w * 0.8, &l).build(&mut md, body, &armor, &glow, "sprocket");
        md.graph[sp].position = Vector3::new(gg.x, gg.y_top - 0.3, gg.zr - 0.15);
        sprockets[side] = sp;
    }
    let tag_name = tag.map(|t| {
        let name = stencil_name(t, 256, 64);
        for (i, s) in [-1.0, 1.0].into_iter().enumerate() {
            let (x, z) = if ty == MbtType::M1a2 { (1.775, 0.9) } else { (1.48, 0.6) };
            decal(
                &mut md,
                turret,
                &format!("mbt.tag{i}"),
                &name,
                0.9,
                0.22,
                s * x,
                0.42,
                z,
                [0.0, s * PI / 2.0, 0.0],
                0.9,
            );
        }
        name
    });
    let mut pg = plane_geometry(p.w * 1.15, p.hull_l * 1.1, 1.0, 1.0);
    pg.rotate_x(-PI / 2.0);
    let shadow = md.add_mesh(g, "", pg, &shadow_m);
    md.scene.meshes.get_mut(&shadow).unwrap().render_order = -1.0;
    md.graph[shadow].position.y = 0.04;
    let glows = glows_of(&md, &glow);
    MbtModel { model: md, ty, body, hull, turret, gun, wheels, sprockets, shadow, glows, tag: tag_name }
}

impl MbtModel {
    /// `update(T, dt, time)`
    pub fn update(&mut self, t: &MbtLook, _dt: f64, _time: f64) {
        let md = &mut self.model;
        let p = self.ty.dims();
        let root = md.root;
        md.graph[root].position = Vector3::new(t.p[0], t.p[1], t.p[2]);
        md.graph[root].set_rotation(Euler::new(0.0, t.yaw, 0.0, Order::XYZ));
        md.graph[self.body].set_rotation(Euler::new(t.pitch, 0.0, -t.roll, Order::XYZ));
        rot(md, self.turret, |e| e.y = t.turret_yaw);
        rot(md, self.gun, |e| e.x = t.gun_pitch);
        for s in 0..2 {
            let a = -t.wheel_spin[s] / p.wheel_r;
            for &w in &self.wheels[s] {
                rot(md, w, |e| e.x = a);
            }
            rot(md, self.sprockets[s], |e| e.x = -t.wheel_spin[s] / (p.wheel_r * 1.15));
        }
        let k = rw_mat(md, if t.alive { "glow" } else { "glowDim" });
        for g in &self.glows {
            md.scene.meshes.get_mut(g).unwrap().material = k.clone();
        }
    }
}
