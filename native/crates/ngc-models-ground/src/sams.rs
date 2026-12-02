//! The geometry of the missile batteries: `game/js/units/defence/sam_sa2.js` (`buildGuideline`, the SA-2 site
//! `buildSA2Site` with its SM-63 launchers, FAN SONG, SPOON REST, cabins and PR-11 loader, and the site's
//! `setState`), `sam_hawk.js` (`buildHawkMissile`, `buildHawkBattery`) and `sam_talon.js` (`buildTalonRound`), on
//! the defence kit ([`crate::defkit`]). Their behaviour (the site logic, the loader's drive, the HAWK's fire control)
//! is ngc-war's: these are the models it moves, by the handles returned here.
//!
//! The rounds are their own models (each baked with its fixed seed) grafted onto the rails, the trailer and the beams
//! after the site's bake, as the JS adds them; the baked material (`baked`) is one object for all.

use crate::defkit::{self as kit, BakeOpts, DefKit, Mat, Paint, Stats, paint};
use crate::defmodels::DefModel;
use ngc_core::jsmath as m;
use ngc_core::three::{Color, ObjId};
use ngc_geo::primitives::{SphereParams, sphere_geometry_with};
use ngc_geo::{Material, Model};
use ngc_models_naval::navkit::graft;
use std::collections::HashMap;
use std::f64::consts::PI;

const D2R: f64 = PI / 180.0;

/// sam_sa2.js `SA2`: the dimension table.
pub mod sa2 {
    pub const MSL_L: f64 = 10.6;
    pub const BODY_D: f64 = 0.50;
    pub const BOOST_D: f64 = 0.65;
    pub const BOOST_L: f64 = 2.75;
    pub const INTER_L: f64 = 0.30;
    pub const NOSE_L: f64 = 1.55;
    pub const BOOST_FIN_SPAN: f64 = 2.56;
    pub const WING_SPAN: f64 = 1.70;
    pub const CANARD_SPAN: f64 = 0.86;
    pub const AIL_SPAN: f64 = 1.22;
    pub const L_BASE: f64 = 6.6;
    pub const L_PIVOT_Y: f64 = 2.05;
    pub const L_RAIL: f64 = 6.0;
    pub const FS_AZ: [f64; 2] = [4.4, 1.5];
    pub const FS_EL: [f64; 2] = [1.6, 4.4];
    pub const FS_DISH: f64 = 1.8;
    pub const FS_LORO: f64 = 1.9;
    pub const SR_W: f64 = 8.6;
    pub const SR_ROWS: usize = 2;
    pub const SR_COLS: usize = 6;
    pub const SR_YAGI: f64 = 2.6;
    pub const SR_MAST: f64 = 3.0;
    pub const TRUCK_L: f64 = 6.92;
    pub const TRUCK_W: f64 = 2.32;
    pub const WHEEL_D: f64 = 1.08;
    pub const SITE_R: f64 = 30.0;
}

/// sam_sa2.js `P`
mod ps {
    use super::{Paint, paint};
    pub const SOV: Paint = paint(0x56603c, 1.0, 1.0, 1.0);
    pub const SOV_DARK: Paint = paint(0x3d4529, 1.0, 1.0, 1.0);
    pub const SOV_LIGHT: Paint = paint(0x6a7348, 1.0, 1.0, 1.0);
    pub const STEEL: Paint = paint(0x5a5d5e, 0.8, 1.0, 1.0);
    pub const BLACK: Paint = paint(0x151617, 0.3, 0.0, 1.0);
    pub const RUBBER: Paint = paint(0x1c1c1b, 0.4, 1.0, 0.0);
    pub const GLASS: Paint = paint(0x1c2a33, 0.1, 0.0, 0.0);
    pub const CANVAS: Paint = paint(0x5f5c3e, 0.8, 1.0, 1.0);
    pub const MSL_WHITE: Paint = paint(0xd9dbd2, 0.35, 0.1, 0.2);
    pub const MSL_GREY: Paint = paint(0xa8ada6, 0.5, 0.1, 1.0);
    pub const NOZZLE: Paint = paint(0x2a2826, 0.4, 0.0, 0.0);
    pub const RED: Paint = paint(0x9a2a20, 0.4, 0.0, 1.0);
    pub const RW_SAND: Paint = paint(0x8a7d5c, 1.0, 1.0, 1.0);
    pub const MESH: Paint = paint(0x6d7466, 0.6, 0.2, 1.0);
}

/// sam_hawk.js `P`
mod ph {
    use super::{Paint, paint};
    pub const OD: Paint = paint(0x4b5132, 1.0, 1.0, 1.0);
    pub const OD_DARK: Paint = paint(0x3a3f28, 1.0, 1.0, 1.0);
    pub const STEEL: Paint = paint(0x5a5d5e, 0.8, 1.0, 1.0);
    pub const BLACK: Paint = paint(0x151617, 0.3, 0.0, 1.0);
    pub const RUBBER: Paint = paint(0x1c1c1b, 0.4, 1.0, 0.0);
    pub const WHITE: Paint = paint(0xeceee8, 0.3, 0.05, 0.1);
    pub const MESH: Paint = paint(0x6d7466, 0.6, 0.2, 1.0);
    pub const YELLOW: Paint = paint(0xb89a2a, 0.5, 1.0, 1.0);
    pub const RADOME: Paint = paint(0xd8d4c4, 0.4, 1.0, 1.0);
}

/// sam_talon.js `P`
mod pt {
    use super::{Paint, paint};
    pub const BODY: Paint = paint(0x6b7258, 0.4, 0.1, 1.0);
    pub const BOOST: Paint = paint(0x5d6650, 0.5, 0.1, 1.0);
    pub const DARK: Paint = paint(0x2a2c2a, 0.3, 0.0, 0.0);
    pub const IFF: Paint = paint(0x7ff6ff, 0.1, 0.0, 0.0);
}

fn ang_diff(a: f64, b: f64) -> f64 {
    let mut d = (b - a) % (2.0 * PI);
    if d > PI {
        d -= 2.0 * PI;
    }
    if d < -PI {
        d += 2.0 * PI;
    }
    d
}

/// A sphere `(r, 6, 4)` with a new `basic(col)` under `p` at (x, y, z).
fn lamp(k: &mut DefKit, p: ObjId, r: f64, col: u32, x: f64, y: f64, z: f64) -> ObjId {
    let lm = k.material("lamp", kit::basic(col));
    let g = sphere_geometry_with(SphereParams {
        radius: r,
        width_segments: 6.0,
        height_segments: 4.0,
        phi_start: 0.0,
        phi_length: PI * 2.0,
        theta_start: 0.0,
        theta_length: PI,
    });
    let o = k.add(p, Mat::Key(&lm), g);
    k.at(o, x, y, z);
    o
}

/// `IFF()`: a new cyan `basic` material.
fn iff(k: &mut DefKit) -> String {
    k.material("iff", kit::basic(0x7ff6ff))
}

/// The cropped-delta surfaces round a body (`fins` of buildGuideline / buildTalonRound): four thin prisms, each in a
/// group rolled about z.
#[allow(clippy::too_many_arguments)]
fn fins4(k: &mut DefKit, p: ObjId, mat: Paint, prof: &dyn Fn() -> Vec<[f64; 2]>, w: f64, roll: f64) {
    for kk in 0..4 {
        let a = roll + kk as f64 * PI / 2.0;
        let f = k.group(p, 0.0, 0.0, 0.0);
        k.rot(f, |e| e.z = a);
        k.prism(f, Mat::Paint(mat), &prof(), w, 0.0);
    }
}

/// A round: the model, its booster (the group the flight visual detaches), the other stage.
pub struct Round {
    pub model: Model,
    pub booster: ObjId,
    pub body: ObjId,
    pub stats: Stats,
}

// =========================================================================== V-750 GUIDELINE

/// `buildGuideline({ baked = true })`: along -z, origin at the missile's middle; `booster` a child group,
/// `body` the sustainer. Baked with seed 75.
pub fn build_guideline(baked: bool) -> Round {
    use Mat::Paint as P;
    use sa2::*;
    let mut k = DefKit::new();
    let g = k.model.root;
    let sus = k.group(g, 0.0, 0.0, 0.0);
    let bst = k.group(g, 0.0, 0.0, 0.0);
    k.part(sus);
    k.part(bst);
    let z0 = -MSL_L / 2.0;
    let (z_nose_end, z_sus_end) = (z0 + NOSE_L, z0 + MSL_L - BOOST_L - INTER_L);
    let (z_boost0, z_end) = (z_sus_end + INTER_L, z0 + MSL_L);
    let (r, rb) = (BODY_D / 2.0, BOOST_D / 2.0);
    k.cyl(sus, P(ps::MSL_WHITE), r * 0.62, 0.0, NOSE_L * 0.55, 0.0, 0.0, z0 + NOSE_L * 0.275, 'z', 12.0);
    k.cyl(sus, P(ps::MSL_WHITE), r, r * 0.62, NOSE_L * 0.45, 0.0, 0.0, z0 + NOSE_L * 0.775, 'z', 12.0);
    k.cyl(sus, P(ps::STEEL), 0.012, 0.012, 0.45, 0.0, 0.0, z0 - 0.18, 'z', 4.0);
    k.cyl(sus, P(ps::MSL_WHITE), r, r, z_sus_end - z_nose_end, 0.0, 0.0, (z_nose_end + z_sus_end) / 2.0, 'z', 14.0);
    for z in [z_nose_end + 0.9, z_nose_end + 2.6, z_nose_end + 4.4] {
        k.cyl(sus, P(ps::MSL_GREY), r + 0.008, r + 0.008, 0.05, 0.0, 0.0, z, 'z', 14.0); // section joints
    }
    for kk in 0..4 {
        let a = kk as f64 * PI / 2.0 + PI / 4.0;
        k.bx(
            sus,
            P(ps::MSL_GREY),
            0.02,
            0.12,
            0.25,
            m::cos(a) * (r + 0.05),
            m::sin(a) * (r + 0.05),
            z_nose_end + 0.4,
            0.0,
            0.0,
            a - PI / 2.0,
        );
    }
    let fins = |k: &mut DefKit,
                p: ObjId,
                mat: Paint,
                span: f64,
                root: f64,
                tip: f64,
                z_le: f64,
                sweep: f64,
                rr: f64,
                roll: f64| {
        let h = span / 2.0 - rr;
        fins4(
            k,
            p,
            mat,
            &|| vec![[z_le, rr], [z_le + sweep, rr + h], [z_le + sweep + tip, rr + h], [z_le + root, rr]],
            0.025,
            roll,
        );
    };
    fins(&mut k, sus, ps::MSL_WHITE, CANARD_SPAN, 0.42, 0.18, z_nose_end - 0.15, 0.22, r, 0.0); // nose canards
    fins(&mut k, sus, ps::MSL_WHITE, WING_SPAN, 1.85, 0.55, z_nose_end + 2.35, 1.15, r, PI / 4.0); // mid wings
    fins(&mut k, sus, ps::MSL_WHITE, AIL_SPAN, 0.62, 0.32, z_sus_end - 0.75, 0.28, r, 0.0); // tail controls
    k.cyl(sus, P(ps::NOZZLE), r * 0.55, r * 0.7, 0.18, 0.0, 0.0, z_sus_end + 0.05, 'z', 10.0);
    k.cyl(bst, P(ps::MSL_GREY), rb, r, INTER_L, 0.0, 0.0, z_sus_end + INTER_L / 2.0, 'z', 14.0);
    k.cyl(bst, P(ps::MSL_GREY), rb, rb, BOOST_L, 0.0, 0.0, z_boost0 + BOOST_L / 2.0, 'z', 14.0);
    for z in [z_boost0 + 0.15, z_end - 0.12] {
        k.cyl(bst, P(ps::STEEL), rb + 0.012, rb + 0.012, 0.08, 0.0, 0.0, z, 'z', 14.0);
    }
    fins(&mut k, bst, ps::MSL_GREY, BOOST_FIN_SPAN, 1.6, 0.75, z_end - 1.72, 0.55, rb, PI / 4.0);
    k.cyl(bst, P(ps::NOZZLE), rb * 0.8, rb * 0.92, 0.12, 0.0, 0.0, z_end + 0.04, 'z', 12.0);
    for kk in 0..4 {
        let a = kk as f64 * PI / 2.0;
        k.cyl(bst, P(ps::BLACK), 0.07, 0.09, 0.06, m::cos(a) * 0.14, m::sin(a) * 0.14, z_end + 0.12, 'z', 8.0);
    }
    k.b(sus, P(ps::RED), 0.04, 0.10, 0.6, r + 0.002, 0.0, z_nose_end + 3.2); // RUNAWAY red band
    let stats = if baked {
        k.bake(BakeOpts { seed: 75.0, mud_h: 0.01, ..BakeOpts::default() })
    } else {
        k.keep_paints();
        k.stats()
    };
    Round { model: k.model, booster: bst, body: sus, stats }
}

// ---- small builders

fn wheel(k: &mut DefKit, p: ObjId, x: f64, y: f64, z: f64, d: f64, w: f64) {
    use Mat::Paint as P;
    k.cyl(p, P(ps::RUBBER), d / 2.0, d / 2.0, w, x, y, z, 'x', 14.0);
    k.cyl(p, P(ps::SOV_DARK), d * 0.28, d * 0.28, w + 0.02, x, y, z, 'x', 10.0);
    k.cyl(p, P(ps::BLACK), d * 0.12, d * 0.12, w + 0.06, x, y, z, 'x', 8.0); // hub
}

/// `zil157(p, mat)` -> (bedZ0, bedY, z0)
fn zil157(k: &mut DefKit, p: ObjId, mat: Paint) -> (f64, f64, f64) {
    use Mat::Paint as P;
    use sa2::*;
    let (l, w, z0, wy) = (TRUCK_L, TRUCK_W, -TRUCK_L / 2.0, WHEEL_D / 2.0);
    for z in [z0 + 1.15, z0 + 1.15 + 3.665, z0 + 1.15 + 3.665 + 1.12] {
        for sd in [-1.0, 1.0] {
            wheel(k, p, sd * (w / 2.0 - 0.2), wy, z, WHEEL_D, 0.32);
        }
    }
    for sd in [-1.0, 1.0] {
        k.b(p, P(ps::SOV_DARK), 0.14, 0.25, l - 0.6, sd * 0.45, wy + 0.25, 0.1); // frame rails
    }
    k.prism(
        p,
        P(mat),
        &[[z0 + 0.15, wy + 0.45], [z0 + 0.15, wy + 1.15], [z0 + 1.6, wy + 1.25], [z0 + 1.6, wy + 0.45]],
        1.2,
        0.0,
    );
    k.b(p, P(ps::SOV_DARK), 1.0, 0.65, 0.05, 0.0, wy + 0.8, z0 + 0.13);
    for i in 0..7 {
        k.b(p, P(ps::BLACK), 0.04, 0.55, 0.04, -0.36 + i as f64 * 0.12, wy + 0.8, z0 + 0.1);
    }
    for sd in [-1.0, 1.0] {
        k.prism(
            p,
            P(mat),
            &[[z0 + 0.4, wy + 0.25], [z0 + 0.55, wy + 0.75], [z0 + 1.6, wy + 0.8], [z0 + 1.7, wy + 0.25]],
            0.5,
            sd * (w / 2.0 - 0.25),
        );
        k.sphere(p, P(ps::GLASS), 0.1, sd * 0.62, wy + 1.0, z0 + 0.14, 8.0, 6.0, PI * 2.0, PI);
    }
    k.b(p, P(ps::STEEL), w - 0.2, 0.18, 0.2, 0.0, wy + 0.3, z0 + 0.08); // bumper
    let cz = z0 + 1.6;
    k.prism(
        p,
        P(mat),
        &[[cz, wy + 0.45], [cz, wy + 1.95], [cz + 0.25, wy + 2.05], [cz + 1.55, wy + 2.05], [cz + 1.55, wy + 0.45]],
        w - 0.3,
        0.0,
    );
    k.bx(p, P(ps::GLASS), w - 0.5, 0.5, 0.03, 0.0, wy + 1.68, cz - 0.01, -0.18, 0.0, 0.0);
    for sd in [-1.0, 1.0] {
        k.b(p, P(ps::GLASS), 0.03, 0.45, 0.6, sd * (w / 2.0 - 0.14), wy + 1.6, cz + 0.6);
        k.b(p, P(ps::BLACK), 0.04, 0.3, 0.18, sd * (w / 2.0 + 0.1), wy + 1.7, cz + 0.05);
    }
    (cz + 1.6, wy + 0.55, z0)
}

/// `vanTrailer(p, w, h, l, mat)`: the roof height.
fn van_trailer(k: &mut DefKit, p: ObjId, w: f64, h: f64, l: f64, mat: Paint) -> f64 {
    use Mat::Paint as P;
    let wy = 0.5;
    for z in [-l * 0.28, l * 0.28] {
        for sd in [-1.0, 1.0] {
            wheel(k, p, sd * (w / 2.0 - 0.25), wy, z, 1.0, 0.3);
        }
    }
    k.b(p, P(ps::SOV_DARK), w - 0.4, 0.2, l - 0.4, 0.0, wy + 0.45, 0.0);
    k.b(p, P(mat), w, h, l, 0.0, wy + 0.55 + h / 2.0, 0.0);
    k.b(p, P(ps::SOV_DARK), w + 0.04, 0.08, l + 0.04, 0.0, wy + 0.55 + h, 0.0);
    for sd in [-1.0, 1.0] {
        k.b(p, P(ps::SOV_DARK), 0.03, h * 0.7, 0.9, sd * (w / 2.0 + 0.01), wy + 0.55 + h * 0.45, l * 0.3);
        k.b(p, P(ps::STEEL), 0.04, 0.05, 0.12, sd * (w / 2.0 + 0.03), wy + 0.55 + h * 0.45, l * 0.3 - 0.35);
    }
    k.cyl(p, P(ps::SOV_DARK), 0.06, 0.06, 2.2, 0.0, wy + 0.4, -l / 2.0 - 1.0, 'z', 6.0); // drawbar
    for sd in [-1.0, 1.0] {
        for z in [-l / 2.0 + 0.3, l / 2.0 - 0.3] {
            k.cyl(p, P(ps::STEEL), 0.06, 0.06, 0.9, sd * (w / 2.0 - 0.15), wy + 0.1, z, 'y', 6.0); // levelling jacks
        }
    }
    wy + 0.55 + h
}

// =========================================================================== SM-63 launcher

/// One SM-63 launcher as built: `root` (seated by the site logic), `az` turntable, `el` beam (its -z the rail), the
/// round's `slot`, the hidden `lamp`, the round's place on the rail (`msl_y`, `msl_z`), the beam's ends, its index and
/// rest bearing (`az0`).
#[derive(Clone, Debug)]
pub struct Sm63 {
    pub root: ObjId,
    pub az: ObjId,
    pub el: ObjId,
    pub slot: ObjId,
    pub lamp: ObjId,
    pub msl_y: f64,
    pub msl_z: f64,
    pub z_r: f64,
    pub z_f: f64,
    pub k: usize,
    pub az0: f64,
    /// the round on the rail (its root)
    pub msl: Option<ObjId>,
}

fn build_sm63(k: &mut DefKit, parent: ObjId, x: f64, z: f64, ry: f64) -> Sm63 {
    use Mat::Paint as P;
    use sa2::*;
    let root = k.group(parent, x, 0.0, z);
    k.rot(root, |e| e.y = ry);
    k.part(root);
    for a in [0.0, PI / 2.0] {
        let b = k.b(root, P(ps::SOV_DARK), 0.4, 0.3, L_BASE, 0.0, 0.18, 0.0);
        k.rot(b, |e| e.y = a + PI / 4.0);
    }
    for kk in 0..4 {
        let a = PI / 4.0 + kk as f64 * PI / 2.0;
        let rr = L_BASE / 2.0 - 0.2;
        k.cyl(root, P(ps::STEEL), 0.09, 0.09, 0.45, m::sin(a) * rr, 0.22, m::cos(a) * rr, 'y', 6.0);
        k.cyl(root, P(ps::SOV_DARK), 0.32, 0.36, 0.08, m::sin(a) * rr, 0.04, m::cos(a) * rr, 'y', 10.0);
    }
    k.cyl(root, P(ps::SOV_DARK), 1.45, 1.55, 0.3, 0.0, 0.35, 0.0, 'y', 16.0);
    let az = k.group(root, 0.0, 0.5, 0.0);
    k.part(az);
    k.prism(az, P(ps::SOV), &[[-2.6, 0.05], [-2.25, 1.25], [1.65, 1.25], [2.0, 0.05]], 2.3, 0.0);
    for sd in [-1.0, 1.0] {
        for kk in 0..3 {
            k.b(az, P(ps::SOV_DARK), 0.03, 0.7, 1.05, sd * 1.16, 0.6, -1.6 + kk as f64 * 1.25);
        }
        k.b(az, P(ps::SOV_LIGHT), 0.5, 0.45, 0.8, sd * 1.35, 0.45, 1.2);
    }
    for sd in [-1.0, 1.0] {
        k.prism(
            az,
            P(ps::SOV),
            &[[0.4, 1.2], [0.8, L_PIVOT_Y - 0.5 + 0.35], [1.6, L_PIVOT_Y - 0.5 + 0.35], [1.75, 1.2]],
            0.2,
            sd * 0.55,
        ); // trunnion cheeks
    }
    let ram = k.cyl(az, P(ps::SOV_DARK), 0.16, 0.2, 1.7, 0.0, 1.0, -1.6, 'y', 8.0);
    k.rot(ram, |e| e.x = -0.65); // the elevating ram
    {
        let d = k.group(az, 0.0, 0.0, 3.6);
        k.bx(d, P(ps::STEEL), 2.6, 0.06, 2.4, 0.0, 0.75, 0.0, -0.55, 0.0, 0.0);
        for sd in [-1.0, 1.0] {
            k.b(d, P(ps::SOV_DARK), 0.1, 1.0, 0.1, sd * 1.1, 0.5, -0.9);
            k.b(d, P(ps::SOV_DARK), 0.1, 0.25, 0.1, sd * 1.1, 0.12, 0.9);
        }
    }
    k.b(az, P(ps::RW_SAND), 0.3, 0.25, 0.3, 0.75, 1.38, -1.8); // RUNAWAY: a sensor box
    let el = k.group(az, 0.0, L_PIVOT_Y - 0.5, 1.2);
    k.part(el);
    let (z_f, z_r) = (-L_RAIL, 0.45);
    k.b(el, P(ps::SOV), 0.55, 0.7, z_r - z_f, 0.0, -0.1, (z_f + z_r) / 2.0);
    k.b(el, P(ps::SOV_DARK), 0.32, 0.08, z_r - z_f - 0.3, 0.0, 0.29, (z_f + z_r) / 2.0);
    for i in 0..7 {
        k.b(el, P(ps::SOV_DARK), 0.57, 0.72, 0.05, 0.0, -0.1, z_f + 0.4 + i as f64 * (z_r - z_f - 0.8) / 6.0); // stiffeners
    }
    k.cyl(el, P(ps::STEEL), 0.12, 0.12, 1.5, 0.0, 0.0, 0.0, 'x', 10.0); // trunnion
    k.cyl(el, P(ps::BLACK), 0.04, 0.04, 2.4, 0.3, 0.1, -1.6, 'z', 6.0); // umbilical
    let lmp = lamp(k, el, 0.07, 0xff2a1a, -0.32, 0.3, z_r - 0.1);
    k.model.graph[lmp].visible = false;
    let i = iff(k);
    k.b(el, Mat::Key(&i), 0.02, 0.05, (z_r - z_f) * 0.8, 0.285, 0.05, (z_f + z_r) / 2.0);
    let msl_y = 0.33 + BOOST_D / 2.0 + 0.03;
    let msl_z = -(MSL_L / 2.0 - BOOST_L - INTER_L);
    let slot = k.group(el, 0.0, msl_y, msl_z);
    Sm63 { root, az, el, slot, lamp: lmp, msl_y, msl_z, z_r, z_f, k: 0, az0: 0.0, msl: None }
}

// =========================================================================== SNR-75 FAN SONG E

/// The FAN SONG antenna post: `root`, `yaw` (the platform), `pitch` (the antenna group), the two troughs, the P-16
/// `dish`, the `lamp`.
#[derive(Clone, Debug)]
pub struct FanSong {
    pub root: ObjId,
    pub yaw: ObjId,
    pub pitch: ObjId,
    pub az_t: ObjId,
    pub el_t: ObjId,
    pub dish: ObjId,
    pub lamp: ObjId,
}

fn trough(k: &mut DefKit, p: ObjId, w: f64, h: f64, x: f64, y: f64, z: f64, vertical: bool) -> ObjId {
    use Mat::Paint as P;
    let t = k.group(p, x, y, z);
    k.part(t);
    let d = 0.9;
    k.b(t, P(ps::SOV_LIGHT), w, h, 0.08, 0.0, 0.0, d / 2.0);
    for sd in [-1.0, 1.0] {
        if vertical {
            k.b(t, P(ps::SOV_LIGHT), 0.08, h, d, sd * w / 2.0, 0.0, 0.0);
        } else {
            k.b(t, P(ps::SOV_LIGHT), w, 0.08, d, 0.0, sd * h / 2.0, 0.0);
        }
    }
    if vertical {
        k.b(t, P(ps::SOV_LIGHT), w, 0.08, d, 0.0, h / 2.0, 0.0);
        k.b(t, P(ps::SOV_LIGHT), w, 0.08, d, 0.0, -h / 2.0, 0.0);
        for i in 0..10 {
            k.b(t, P(ps::MESH), w - 0.15, 0.03, d - 0.15, 0.0, -h / 2.0 + 0.3 + i as f64 * (h - 0.6) / 9.0, 0.0);
        }
        k.b(t, P(ps::SOV_DARK), 0.5, h * 0.9, 0.35, 0.0, 0.0, d / 2.0 + 0.2);
    } else {
        for sd in [-1.0, 1.0] {
            k.b(t, P(ps::SOV_LIGHT), 0.08, h, d, sd * w / 2.0, 0.0, 0.0);
        }
        for i in 0..12 {
            k.b(t, P(ps::MESH), 0.03, h - 0.15, d - 0.15, -w / 2.0 + 0.3 + i as f64 * (w - 0.6) / 11.0, 0.0, 0.0);
        }
        k.b(t, P(ps::SOV_DARK), w * 0.9, 0.5, 0.35, 0.0, 0.0, d / 2.0 + 0.2);
    }
    for i in 0..8 {
        let fi = i as f64;
        let (rx, ry) = if vertical {
            (0.3, -h / 2.0 + 0.4 + fi * (h - 0.8) / 7.0)
        } else {
            (-w / 2.0 + 0.4 + fi * (w - 0.8) / 7.0, 0.3)
        };
        k.cyl(t, P(ps::STEEL), 0.025, 0.025, 0.02, rx, ry, d / 2.0 + 0.05, 'z', 5.0); // rivets / bolts
    }
    t
}

fn build_fan_song(k: &mut DefKit, parent: ObjId, team: &str) -> FanSong {
    use Mat::Paint as P;
    use sa2::*;
    let root = k.group(parent, 0.0, 0.0, 0.0);
    k.part(root);
    let roof = van_trailer(k, root, 2.4, 1.6, 4.4, ps::SOV_DARK);
    k.b(root, Mat::Key(team), 0.9, 0.02, 0.6, 0.0, roof + 0.01, 1.2);
    let yaw = k.group(root, 0.0, roof, 0.0);
    k.part(yaw);
    k.cyl(yaw, P(ps::STEEL), 1.2, 1.3, 0.3, 0.0, 0.15, 0.0, 'y', 16.0);
    let (px0, px1, py) = (-1.9, 3.0, 0.9);
    for z in [-0.9, 0.9] {
        k.b(yaw, P(ps::SOV), px1 - px0, 0.1, 0.1, (px0 + px1) / 2.0, py, z);
        k.b(yaw, P(ps::SOV), px1 - px0, 0.08, 0.08, (px0 + px1) / 2.0, py - 0.6, z);
        for n in 0..7 {
            let x = px0 + n as f64 * (px1 - px0) / 6.0;
            let d = k.b(yaw, P(ps::SOV), 0.06, 0.8, 0.06, x + 0.2, py - 0.3, z);
            k.rot(d, |e| e.z = (if n % 2 != 0 { 1.0 } else { -1.0 }) * 0.6);
        }
        k.b(yaw, P(ps::STEEL), px1 - px0, 0.04, 0.04, (px0 + px1) / 2.0, py + 1.0, z * 1.05);
        for n in 0..5 {
            k.b(yaw, P(ps::STEEL), 0.04, 1.0, 0.04, px0 + 0.3 + n as f64 * 1.3, py + 0.5, z * 1.05);
        }
    }
    k.b(yaw, P(ps::MESH), px1 - px0, 0.04, 1.8, (px0 + px1) / 2.0, py + 0.05, 0.0);
    k.b(yaw, P(ps::SOV_DARK), 1.2, 0.9, 1.2, 0.0, 0.4, 0.0); // the turning pedestal
    {
        let i = iff(k);
        let s1 = k.b(yaw, Mat::Key(&i), 0.02, 0.06, 4.6, 0.3, py + 0.12, 0.95);
        k.rot(s1, |e| e.y = PI / 2.0);
    }
    let pitch = k.group(yaw, 0.2, py + 1.2, -0.2);
    k.part(pitch);
    k.cyl(pitch, P(ps::STEEL), 0.12, 0.12, 1.6, 0.0, 0.0, 0.3, 'z', 8.0);
    let az_t = trough(k, pitch, FS_AZ[0], FS_AZ[1], 0.6, 0.15, 0.0, false);
    let el_t = trough(k, pitch, FS_EL[0], FS_EL[1], -FS_AZ[0] / 2.0 - 0.6, -0.6, 0.1, true);
    for x in [-0.4, 1.6] {
        let l = k.group(pitch, x, FS_AZ[1] / 2.0 + 0.15 + FS_LORO / 2.0, 0.1);
        k.cyl(l, P(ps::SOV_LIGHT), FS_LORO / 2.0, FS_LORO / 2.0 * 0.8, 0.45, 0.0, 0.0, 0.0, 'z', 18.0);
        for kk in 0..6 {
            let r = k.b(l, P(ps::MESH), 0.05, FS_LORO * 0.48, 0.02, 0.0, 0.0, -0.24);
            k.rot(r, |e| e.z = kk as f64 * PI / 6.0);
        }
        k.cyl(l, P(ps::SOV_DARK), 0.15, 0.15, 0.5, 0.0, 0.0, 0.3, 'z', 8.0);
    }
    k.cyl(pitch, P(ps::STEEL), 0.07, 0.07, 1.8, FS_AZ[0] / 2.0 + 1.3, -0.25, 0.1, 'x', 6.0);
    let dish = k.group(pitch, FS_AZ[0] / 2.0 + 2.3, -0.25, -0.1);
    k.part(dish);
    k.cyl(dish, P(ps::SOV_LIGHT), FS_DISH / 2.0, FS_DISH / 2.0 * 0.85, 0.3, 0.0, 0.0, 0.0, 'z', 18.0);
    for kk in 0..4 {
        let r = k.b(dish, P(ps::MESH), 0.05, FS_DISH * 0.95, 0.02, 0.0, 0.0, -0.16);
        k.rot(r, |e| e.z = kk as f64 * PI / 4.0);
    }
    k.cyl(dish, P(ps::BLACK), 0.06, 0.06, 0.6, 0.0, 0.0, -0.25, 'z', 6.0);
    let lmp = lamp(k, yaw, 0.09, 0xff2a1a, 0.0, 1.0, 0.6);
    FanSong { root, yaw, pitch, az_t, el_t, dish, lamp: lmp }
}

// =========================================================================== P-12 SPOON REST, PR-11, cabins

fn build_spoon_rest(k: &mut DefKit, parent: ObjId, x: f64, z: f64, ry: f64) -> (ObjId, ObjId) {
    use Mat::Paint as P;
    use sa2::*;
    let root = k.group(parent, x, 0.0, z);
    k.rot(root, |e| e.y = ry);
    k.part(root);
    let (bed_z0, bed_y, tz0) = zil157(k, root, ps::SOV);
    let body_l = TRUCK_L - (bed_z0 - tz0) - 0.1;
    let (bz, w) = (bed_z0 + body_l / 2.0, TRUCK_W);
    k.b(root, P(ps::SOV_DARK), w, 0.12, body_l, 0.0, bed_y + 0.06, bz); // bed
    for sd in [-1.0, 1.0] {
        for i in 0..5 {
            k.b(root, P(ps::SOV), 0.05, 0.1, body_l, sd * (w / 2.0 - 0.02), bed_y + 0.3 + i as f64 * 0.28, bz);
        }
        for i in 0..6 {
            k.b(
                root,
                P(ps::SOV_DARK),
                0.08,
                1.6,
                0.08,
                sd * (w / 2.0 - 0.02),
                bed_y + 0.8,
                bz - body_l / 2.0 + 0.1 + i as f64 * (body_l - 0.2) / 5.0,
            );
        }
    }
    k.b(root, P(ps::CANVAS), w + 0.06, 0.06, body_l * 0.75, 0.0, bed_y + 1.7, bz - body_l * 0.12);
    k.b(root, P(ps::CANVAS), w * 0.7, 0.2, body_l * 0.75, 0.0, bed_y + 1.8, bz - body_l * 0.12);
    let mz = bz + body_l / 2.0 - 0.7;
    let top = bed_y + 1.7 + SR_MAST;
    for [dx, dz] in [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]] {
        k.b(root, P(ps::SOV_DARK), 0.06, top - bed_y, 0.06, dx, (top + bed_y) / 2.0, mz + dz);
    }
    for i in 0..8 {
        let y = bed_y + 0.4 + i as f64 * (top - bed_y - 0.5) / 7.0;
        k.b(root, P(ps::SOV_DARK), 0.55, 0.04, 0.04, 0.0, y, mz - 0.25);
        k.b(root, P(ps::SOV_DARK), 0.04, 0.04, 0.55, 0.25, y, mz);
    }
    let radar = k.group(root, 0.0, top, mz);
    k.part(radar);
    k.cyl(radar, P(ps::SOV_DARK), 0.25, 0.25, 0.5, 0.0, 0.25, 0.0, 'y', 10.0);
    let (wa, cols) = (SR_W, SR_COLS);
    k.b(radar, P(ps::SOV_DARK), wa, 0.14, 0.14, 0.0, 0.6, 0.35); // the horizontal boom
    for c in 0..cols {
        let yx = -wa / 2.0 + (c as f64 + 0.5) * wa / cols as f64;
        k.b(radar, P(ps::SOV_DARK), 0.06, 2.6, 0.06, yx, 0.6, 0.35); // the post
        for yy in [-0.55, 1.75] {
            k.cyl(radar, P(ps::STEEL), 0.03, 0.03, SR_YAGI, yx, 0.6 + yy, 0.35 - SR_YAGI / 2.0, 'z', 5.0);
            for e in 0..7 {
                let fe = e as f64;
                k.b(radar, P(ps::STEEL), 0.95 - fe * 0.05, 0.02, 0.02, yx, 0.6 + yy, 0.2 - fe * SR_YAGI / 7.0);
            }
            for sd in [-1.0, 1.0] {
                let f = k.group(radar, yx + sd * 0.12, 0.6 + yy, 0.42);
                k.rot(f, |e| e.y = sd * 0.9);
                for fy in [-0.4, 0.4] {
                    k.b(f, P(ps::STEEL), 0.02, 0.02, 0.5, 0.0, fy, 0.25 * 0.0);
                }
                k.b(f, P(ps::STEEL), 0.02, 0.82, 0.02, 0.0, 0.0, 0.25);
            }
        }
    }
    (root, radar)
}

/// The PR-11 loader as built: `root`, the round's `slot`, the trailer's rear end, the round.
#[derive(Clone, Debug)]
pub struct Pr11 {
    pub root: ObjId,
    pub slot: ObjId,
    pub rear_z: f64,
    pub msl: Option<ObjId>,
}

fn build_pr11(k: &mut DefKit, parent: ObjId) -> Pr11 {
    use Mat::Paint as P;
    let root = k.group(parent, 0.0, 0.0, 0.0);
    k.part(root);
    let trc = k.group(root, 0.0, 0.0, -5.2);
    zil157(k, trc, ps::SOV);
    let (ty, tz0, tl) = (1.25, -5.2 + 1.2, 9.6);
    k.b(root, P(ps::SOV_DARK), 0.9, 0.25, tl, 0.0, ty, tz0 + tl / 2.0);
    for sd in [-1.0, 1.0] {
        k.b(root, P(ps::SOV), 0.18, 0.4, tl - 1.0, sd * 0.85, ty - 0.1, tz0 + tl / 2.0 + 0.3);
    }
    for z in [tz0 + tl - 1.8, tz0 + tl - 0.75] {
        for sd in [-1.0, 1.0] {
            wheel(k, root, sd * 1.0, 0.54, z, 1.08, 0.36);
        }
    }
    for z in [tz0 + 1.5, tz0 + 4.5, tz0 + 7.6] {
        k.b(root, P(ps::SOV), 1.5, 0.12, 0.25, 0.0, ty + 0.2, z);
        for sd in [-1.0, 1.0] {
            k.b(root, P(ps::SOV), 0.1, 0.55, 0.25, sd * 0.5, ty + 0.45, z); // cradles
        }
    }
    k.b(root, P(ps::SOV_DARK), 1.2, 0.5, 0.4, 0.0, ty + 0.35, tz0 + tl - 0.15);
    let i = iff(k);
    k.b(root, Mat::Key(&i), 0.02, 0.05, 6.0, 0.95, ty + 0.05, tz0 + 4.5);
    let slot = k.group(root, 0.0, ty + 0.62, tz0 + tl / 2.0 + 0.1);
    Pr11 { root, slot, rear_z: tz0 + tl, msl: None }
}

fn build_cabin(k: &mut DefKit, parent: ObjId, x: f64, z: f64, ry: f64, l: f64) -> ObjId {
    use Mat::Paint as P;
    let root = k.group(parent, x, 0.0, z);
    k.rot(root, |e| e.y = ry);
    k.part(root);
    let roof = van_trailer(k, root, 2.3, 2.1, l, ps::SOV);
    k.b(root, P(ps::STEEL), 0.8, 0.5, 0.6, 0.5, roof + 0.25, l * 0.2); // A/C unit
    k.cyl(root, P(ps::STEEL), 0.04, 0.04, 2.5, -0.9, roof + 1.25, -l * 0.35, 'y', 5.0); // whip
    root
}

// =========================================================================== the site

/// The SA-2 site as built (`buildSA2Site`): the unit's contract (FAN SONG `yaw` / `pitch` / `dish` / `lamp`, the
/// SPOON REST `radar`, the team material) and the parts the site logic moves.
pub struct Sa2Site {
    pub model: Model,
    pub team: String,
    pub fan: FanSong,
    pub spoon_root: ObjId,
    pub radar: ObjId,
    pub cabins: Vec<ObjId>,
    pub launchers: Vec<Sm63>,
    pub loader: Pr11,
    pub stats: Stats,
    /// `ud.setState`'s per-mesh dark copies (`userData.dmat`) and the originals (`userData.base`)
    pub dmat: HashMap<ObjId, (String, String)>,
}

fn graft_round(model: &mut Model, slot: ObjId, r: &Round, prefix: &str) -> ObjId {
    let ids = graft(model, slot, &r.model, &|key: &str| {
        if key == kit::BAKED { key.to_string() } else { format!("{prefix}{key}") }
    });
    ids[&r.model.root]
}

/// `buildSA2Site(side = 2, { teamMat })`: `team` the caller's team material (models.js passes `teamMat(side)`), or
/// `None` for the site's own.
pub fn build_sa2_site_with(side: u8, team: Option<Material>) -> Sa2Site {
    use Mat::Paint as P;
    use sa2::*;
    let mut k = DefKit::new();
    let g = k.model.root;
    let team = match team {
        Some(t) => k.material("team", t),
        None => {
            let hex = match side {
                1 => 0x33bbff,
                2 => 0xff3322,
                _ => 0xc8c8bc,
            };
            k.material("team", kit::lam(hex, Some(if side == 2 { 0x440a06 } else { 0x0a2a44 })))
        }
    };
    let fan = build_fan_song(&mut k, g, &team);
    let (spoon_root, radar) = build_spoon_rest(&mut k, g, -15.0, 13.0, 0.9);
    let cabins = vec![build_cabin(&mut k, g, 8.5, 6.5, -0.4, 5.5), build_cabin(&mut k, g, 9.5, -6.0, 0.3, 4.5)];
    let mut launchers = Vec::new();
    for kk in 0..6 {
        let a = kk as f64 * PI / 3.0 + PI / 6.0;
        let (x, z) = (m::sin(a) * SITE_R, m::cos(a) * SITE_R);
        let mut l = build_sm63(&mut k, g, x, z, a + PI);
        for i in 0..26 {
            for r in 0..2 {
                let b = (i as f64 + r as f64 * 0.5) / 26.0 * PI * 2.0;
                if ang_diff(b, 0.0).abs() < 0.5 {
                    continue;
                }
                k.bx(
                    l.root,
                    P(ps::CANVAS),
                    1.15,
                    0.32,
                    0.6,
                    m::sin(b) * 5.3,
                    0.17 + r as f64 * 0.32,
                    m::cos(b) * 5.3,
                    0.0,
                    b,
                    0.0,
                );
            }
        }
        l.k = kk;
        l.az0 = a + PI;
        launchers.push(l);
    }
    let mut pr = build_pr11(&mut k, g);
    k.at(pr.root, 6.0, 0.0, 13.0);
    k.rot(pr.root, |e| e.y = PI * 0.85);
    let stats = k.bake(BakeOpts { seed: 752.0, mud_h: 0.9, ..BakeOpts::default() });
    let mut model = k.model;
    for (i, l) in launchers.iter_mut().enumerate() {
        let m_ = build_guideline(true);
        l.msl = Some(graft_round(&mut model, l.slot, &m_, &format!("msl{i}.")));
    }
    let pm = build_guideline(true);
    pr.msl = Some(graft_round(&mut model, pr.slot, &pm, "msl6."));
    Sa2Site { model, team, fan, spoon_root, radar, cabins, launchers, loader: pr, stats, dmat: HashMap::new() }
}

/// `BUILD.sa2(side)`: the site with `teamMat(side)`.
pub fn build_sa2_site(side: u8) -> Sa2Site {
    build_sa2_site_with(side, Some(kit::team_mat(side)))
}

impl Sa2Site {
    /// `ud.setState(st)` (war.js killStruct / restoreStruct): `dead` lays the antennas down, hides the rounds and
    /// scorches every baked mesh (a dark copy of its material per mesh, made once); alive puts them back.
    pub fn set_state(&mut self, dead: bool) {
        fn set(md: &mut Model, o: ObjId, f: &dyn Fn(&mut ngc_core::three::Euler)) {
            let mut e = md.graph[o].rotation();
            f(&mut e);
            md.graph[o].set_rotation(e);
        }
        let md = &mut self.model;
        set(md, self.fan.pitch, &|e| e.x = if dead { -0.5 } else { 0.15 });
        set(md, self.fan.yaw, &|e| e.z = if dead { 0.12 } else { 0.0 });
        set(md, self.radar, &|e| e.z = if dead { 0.5 } else { 0.0 });
        for l in &self.launchers {
            md.graph[l.lamp].visible = false;
            if let Some(ms) = l.msl {
                md.graph[ms].visible = !dead;
            }
            if dead {
                set(md, l.el, &|e| e.x = -0.05);
                set(md, l.az, &|e| e.z = 0.08);
            }
        }
        if let Some(ms) = self.loader.msl {
            md.graph[ms].visible = !dead;
        }
        let dark = Color::from_hex(0x5e5852 as f64);
        for o in md.graph.subtree(md.root) {
            if md.graph[o].name != "baked" {
                continue;
            }
            let Some(part) = md.scene.meshes.get(&o) else { continue };
            let cur = part.material.clone();
            let (base, dm) = match self.dmat.get(&o) {
                Some(x) => x.clone(),
                None => (cur.clone(), String::new()),
            };
            if dead {
                let dm = if dm.is_empty() {
                    let mut c = md.material(&cur).unwrap().clone();
                    c.key = format!("{cur}#dead{o:?}");
                    c.color = dark;
                    c.detail = None;
                    c.patches.clear();
                    md.add_material(c)
                } else {
                    dm
                };
                md.scene.meshes.get_mut(&o).unwrap().material = dm.clone();
                self.dmat.insert(o, (base, dm));
            } else {
                md.scene.meshes.get_mut(&o).unwrap().material = base.clone();
                self.dmat.insert(o, (base, dm));
            }
        }
    }

    /// The site as a [`DefModel`] (models.js `BUILD.sa2`'s contract: no spin, muzzles or cells, h 4).
    pub fn into_def_model(self) -> DefModel {
        DefModel {
            model: self.model,
            kind: "sa2",
            yaw: self.fan.yaw,
            pitch: self.fan.pitch,
            spin: Vec::new(),
            radar: Some(self.radar),
            dish: Some(self.fan.dish),
            muzzles: Vec::new(),
            cells: Vec::new(),
            lamp: self.fan.lamp,
            flashes: Vec::new(),
            team: self.team,
            glow: None,
            fin_m: None,
            lens: None,
            vents: Vec::new(),
            h: 4.0,
            carrier: None,
            canvases: Vec::new(),
            stats: self.stats,
        }
    }
}

// =========================================================================== HAWK

/// sam_hawk.js `HAWK`
pub mod hawk {
    pub const MSL_L: f64 = 5.03;
    pub const MSL_D: f64 = 0.36;
    pub const SPAN: f64 = 1.19;
}

/// `buildHawkMissile()`: the MIM-23B, baked with seed 23.
pub fn build_hawk_missile() -> Round {
    use Mat::Paint as P;
    use hawk::*;
    let mut k = DefKit::new();
    let g = k.model.root;
    let b = k.group(g, 0.0, 0.0, 0.0);
    k.part(b);
    let (r, z0, z1) = (MSL_D / 2.0, -MSL_L / 2.0, MSL_L / 2.0);
    k.cyl(b, P(ph::RADOME), r, 0.02, 0.85, 0.0, 0.0, z0 + 0.425, 'z', 12.0);
    k.cyl(b, P(ph::WHITE), r, r, MSL_L - 0.85, 0.0, 0.0, (z0 + 0.85 + z1) / 2.0, 'z', 12.0);
    k.cyl(b, P(ph::YELLOW), r + 0.004, r + 0.004, 0.08, 0.0, 0.0, z0 + 1.3, 'z', 12.0); // the warhead band
    for kk in 0..4 {
        let f = k.group(b, 0.0, 0.0, 0.0);
        k.rot(f, |e| e.z = kk as f64 * PI / 2.0 + PI / 4.0);
        k.prism(
            f,
            P(ph::WHITE),
            &[[z1 - 2.1, r], [z1 - 0.55, SPAN / 2.0], [z1 - 0.12, SPAN / 2.0], [z1 - 0.12, r]],
            0.02,
            0.0,
        );
    }
    k.cyl(b, P(ph::BLACK), r * 0.7, r * 0.8, 0.1, 0.0, 0.0, z1 + 0.04, 'z', 10.0);
    let stats = k.bake(BakeOpts { seed: 23.0, mud_h: 0.01, ..BakeOpts::default() });
    Round { model: k.model, booster: b, body: b, stats }
}

fn wheel_pair(k: &mut DefKit, p: ObjId, x: f64, z: f64, d: f64, w: f64) {
    use Mat::Paint as P;
    for sd in [-1.0, 1.0] {
        k.cyl(p, P(ph::RUBBER), d / 2.0, d / 2.0, 0.28, x + sd * w / 2.0, d / 2.0, z, 'x', 12.0);
        k.cyl(p, P(ph::OD_DARK), d * 0.25, d * 0.25, 0.3, x + sd * w / 2.0, d / 2.0, z, 'x', 8.0);
    }
    k.cyl(p, P(ph::OD_DARK), 0.06, 0.06, w, x, d / 2.0, z, 'x', 6.0);
}

fn trailer(k: &mut DefKit, p: ObjId, w: f64, l: f64, h: f64) -> f64 {
    use Mat::Paint as P;
    wheel_pair(k, p, 0.0, l * 0.25, 0.9, w);
    k.b(p, P(ph::OD_DARK), w - 0.3, 0.2, l, 0.0, 0.75, 0.0);
    k.cyl(p, P(ph::OD_DARK), 0.05, 0.05, 2.0, 0.0, 0.6, -l / 2.0 - 0.9, 'z', 6.0);
    for sd in [-1.0, 1.0] {
        for z in [-l / 2.0 + 0.3, l / 2.0 - 0.3] {
            k.cyl(p, P(ph::STEEL), 0.05, 0.05, 0.8, sd * (w / 2.0 - 0.1), 0.4, z, 'y', 6.0);
        }
    }
    0.85 + h
}

/// One M192 launcher as built: `root`, `az`, `el`, the three rounds' slots, the rounds (their roots).
#[derive(Clone, Debug)]
pub struct M192 {
    pub root: ObjId,
    pub az: ObjId,
    pub el: ObjId,
    pub slots: Vec<ObjId>,
    pub msl: Vec<ObjId>,
}

fn build_m192(k: &mut DefKit, parent: ObjId, x: f64, z: f64, ry: f64) -> M192 {
    use Mat::Paint as P;
    let root = k.group(parent, x, 0.0, z);
    k.rot(root, |e| e.y = ry);
    k.part(root);
    for a in [0.0, PI / 2.0] {
        let bb = k.b(root, P(ph::OD_DARK), 0.3, 0.25, 5.0, 0.0, 0.3, 0.0);
        k.rot(bb, |e| e.y = a + PI / 4.0);
    }
    for kk in 0..4 {
        let a = PI / 4.0 + kk as f64 * PI / 2.0;
        k.cyl(root, P(ph::STEEL), 0.25, 0.28, 0.06, m::sin(a) * 2.4, 0.03, m::cos(a) * 2.4, 'y', 8.0);
    }
    wheel_pair(k, root, 0.0, 1.2, 0.85, 2.3);
    k.cyl(root, P(ph::OD), 0.75, 0.85, 0.6, 0.0, 0.7, 0.0, 'y', 14.0);
    let az = k.group(root, 0.0, 1.0, 0.0);
    k.part(az);
    k.cyl(az, P(ph::OD), 0.7, 0.75, 0.25, 0.0, 0.12, 0.0, 'y', 14.0);
    for sd in [-1.0, 1.0] {
        k.prism(az, P(ph::OD), &[[-0.6, 0.2], [-0.3, 1.0], [0.4, 1.0], [0.7, 0.2]], 0.15, sd * 0.45);
    }
    k.b(az, P(ph::OD_DARK), 0.7, 0.5, 0.6, 0.0, 0.45, 0.7);
    let el = k.group(az, 0.0, 1.0, 0.0);
    k.part(el);
    k.cyl(el, P(ph::STEEL), 0.1, 0.1, 1.2, 0.0, 0.0, 0.0, 'x', 8.0);
    k.b(el, P(ph::OD), 1.7, 0.2, 0.45, 0.0, 0.1, 0.0);
    k.b(el, P(ph::OD), 0.2, 0.9, 0.45, 0.0, 0.5, 0.0);
    let mut slots = Vec::new();
    for [sx, sy] in [[-0.66, 0.3], [0.0, 0.95], [0.66, 0.3]] {
        k.b(el, P(ph::OD_DARK), 0.16, 0.2, 3.0, sx, sy, -0.7);
        slots.push(k.group(el, sx, sy - 0.1 - hawk::MSL_D / 2.0 - 0.02, -0.9));
    }
    M192 { root, az, el, slots, msl: Vec::new() }
}

/// The HAWK platoon as built (`buildHawkBattery`): three launchers (beams at 12 degrees, three rounds each), the
/// PAR's and CWAR's turning antennas (`rot`), the HPIR's `az` / `el`, the command post.
pub struct HawkBattery {
    pub model: Model,
    pub lnch: Vec<M192>,
    pub par: (ObjId, ObjId),
    pub cwar: (ObjId, ObjId),
    /// (root, az, el)
    pub hpir: (ObjId, ObjId, ObjId),
    pub pcp: ObjId,
    pub stats: Stats,
}

/// `buildHawkBattery()`: baked with seed 1960, the rounds after.
pub fn build_hawk_battery() -> HawkBattery {
    use Mat::Paint as P;
    let mut k = DefKit::new();
    let g = k.model.root;
    let mut lnch: Vec<M192> =
        [[-34.0, -26.0], [0.0, -36.0], [34.0, -26.0]].iter().map(|&[x, z]| build_m192(&mut k, g, x, z, 0.0)).collect();
    let par = {
        let root = k.group(g, -18.0, 0.0, 10.0);
        k.rot(root, |e| e.y = 0.3);
        k.part(root);
        let top = trailer(&mut k, root, 2.2, 4.2, 1.0);
        k.b(root, P(ph::OD), 1.8, 1.0, 2.6, 0.0, top - 0.5, 0.4);
        k.cyl(root, P(ph::STEEL), 0.25, 0.3, 1.2, 0.0, top + 0.6, -0.4, 'y', 10.0);
        let rot = k.group(root, 0.0, top + 1.2, -0.4);
        k.part(rot);
        for i in -4..=4 {
            let a = i as f64 * 0.09;
            let p = k.bx(
                rot,
                P(ph::MESH),
                0.55,
                1.6,
                0.05,
                m::sin(a) * 2.6,
                0.9,
                -m::cos(a) * 0.5 + 0.5 - 0.5,
                0.0,
                a,
                0.0,
            );
            k.rot(p, |e| e.x = -0.15);
        }
        k.b(rot, P(ph::STEEL), 4.6, 0.08, 0.08, 0.0, 0.1, 0.1);
        k.b(rot, P(ph::STEEL), 0.1, 1.7, 0.1, 0.0, 0.9, 0.15);
        k.cyl(rot, P(ph::STEEL), 0.04, 0.04, 1.6, 0.0, 0.6, -0.9, 'z', 6.0);
        k.b(rot, P(ph::BLACK), 0.35, 0.25, 0.25, 0.0, 0.55, -1.7);
        (root, rot)
    };
    let cwar = {
        let root = k.group(g, 18.0, 0.0, 10.0);
        k.rot(root, |e| e.y = -0.3);
        k.part(root);
        let top = trailer(&mut k, root, 2.0, 3.6, 1.0);
        k.b(root, P(ph::OD), 1.6, 0.8, 2.2, 0.0, top - 0.6, 0.3);
        k.cyl(root, P(ph::STEEL), 0.2, 0.25, 0.8, 0.0, top + 0.4, -0.3, 'y', 10.0);
        let rot = k.group(root, 0.0, top + 0.8, -0.3);
        k.part(rot);
        for y in [0.35, 1.15] {
            k.b(rot, P(ph::OD), 1.6, 0.7, 0.35, 0.0, y, 0.0);
            k.b(rot, P(ph::MESH), 1.5, 0.6, 0.02, 0.0, y, -0.19);
        }
        (root, rot)
    };
    let hpir = {
        let root = k.group(g, 0.0, 0.0, -6.0);
        k.rot(root, |e| e.y = 0.0);
        k.part(root);
        let top = trailer(&mut k, root, 2.1, 3.8, 1.0);
        k.b(root, P(ph::OD), 1.7, 0.9, 2.4, 0.0, top - 0.55, 0.3);
        let az = k.group(root, 0.0, top, -0.2);
        k.part(az);
        k.cyl(az, P(ph::OD), 0.45, 0.5, 0.5, 0.0, 0.25, 0.0, 'y', 12.0);
        k.b(az, P(ph::OD_DARK), 0.9, 0.9, 0.6, 0.0, 0.9, 0.0);
        let el = k.group(az, 0.0, 1.2, 0.0);
        k.part(el);
        k.cyl(el, P(ph::STEEL), 0.08, 0.08, 2.6, 0.0, 0.0, 0.0, 'x', 8.0);
        for sx in [-0.8, 0.8] {
            k.cyl(el, P(ph::OD), 0.78, 0.7, 0.45, sx, 0.0, -0.1, 'z', 18.0);
            k.cyl(el, P(ph::MESH), 0.68, 0.68, 0.02, sx, 0.0, -0.33, 'z', 18.0);
            k.cyl(el, P(ph::BLACK), 0.04, 0.04, 0.5, sx, 0.0, -0.3, 'z', 6.0);
        }
        (root, az, el)
    };
    let pcp = k.group(g, 0.0, 0.0, 18.0);
    k.part(pcp);
    {
        let top = trailer(&mut k, pcp, 2.3, 5.0, 2.0);
        k.b(pcp, P(ph::OD), 2.3, 2.0, 5.0, 0.0, top - 1.0, 0.0);
        k.cyl(pcp, P(ph::STEEL), 0.04, 0.04, 3.0, 0.8, top + 1.5, 1.8, 'y', 5.0);
    }
    let stats = k.bake(BakeOpts { seed: 1960.0, mud_h: 0.8, ..BakeOpts::default() });
    let mut model = k.model;
    let mut n = 0;
    for l in &mut lnch {
        for &s in &l.slots {
            let r = build_hawk_missile();
            l.msl.push(graft_round(&mut model, s, &r, &format!("msl{n}.")));
            n += 1;
        }
        let mut e = model.graph[l.el].rotation();
        e.x = 12.0 * D2R;
        model.graph[l.el].set_rotation(e);
    }
    HawkBattery { model, lnch, par, cwar, hpir, pcp, stats }
}

// =========================================================================== TALON round

/// sam_talon.js `TALON_RND`
pub mod talon_rnd {
    pub const L: f64 = 3.2;
    pub const DART_L: f64 = 1.85;
    pub const DART_D: f64 = 0.09;
    pub const BOOST_L: f64 = 1.35;
    pub const BOOST_D: f64 = 0.17;
}

/// `buildTalonRound()`: the dart (`body`) and its booster, baked with seed 57.
pub fn build_talon_round() -> Round {
    use Mat::Paint as P;
    use talon_rnd::*;
    let mut k = DefKit::new();
    let g = k.model.root;
    let dart = k.group(g, 0.0, 0.0, 0.0);
    let bst = k.group(g, 0.0, 0.0, 0.0);
    k.part(dart);
    k.part(bst);
    let (z0, r, rb) = (-L / 2.0, DART_D / 2.0, BOOST_D / 2.0);
    let zd = z0 + DART_L;
    k.cyl(dart, P(pt::DARK), r, 0.004, 0.32, 0.0, 0.0, z0 + 0.16, 'z', 8.0); // nose
    k.cyl(dart, P(pt::BODY), r, r, DART_L - 0.32, 0.0, 0.0, (z0 + 0.32 + zd) / 2.0, 'z', 8.0);
    let fins = |k: &mut DefKit, p: ObjId, mat: Paint, span: f64, root: f64, tip: f64, z_le: f64, rr: f64, roll: f64| {
        fins4(
            k,
            p,
            mat,
            &|| {
                vec![
                    [z_le, rr],
                    [z_le + root * 0.3, span / 2.0],
                    [z_le + root * 0.3 + tip, span / 2.0],
                    [z_le + root, rr],
                ]
            },
            0.012,
            roll,
        );
    };
    fins(&mut k, dart, pt::BODY, 0.2, 0.12, 0.05, z0 + 0.4, r, 0.0); // canards
    fins(&mut k, dart, pt::BODY, 0.26, 0.22, 0.1, zd - 0.26, r, PI / 4.0); // tail fins
    k.cyl(bst, P(pt::BOOST), r, rb, 0.12, 0.0, 0.0, zd + 0.06, 'z', 10.0); // the coupling cone
    k.cyl(bst, P(pt::BOOST), rb, rb, BOOST_L - 0.12, 0.0, 0.0, zd + 0.12 + (BOOST_L - 0.12) / 2.0, 'z', 10.0);
    fins(&mut k, bst, pt::BOOST, 0.42, 0.34, 0.16, z0 + L - 0.38, rb, PI / 4.0);
    k.cyl(bst, P(pt::DARK), rb * 0.7, rb * 0.85, 0.06, 0.0, 0.0, z0 + L + 0.02, 'z', 8.0);
    k.b(bst, P(pt::IFF), 0.01, 0.03, 0.4, rb + 0.004, 0.0, zd + 0.6); // RUNAWAY IFF strip
    let stats = k.bake(BakeOpts { seed: 57.0, mud_h: 0.01, ..BakeOpts::default() });
    Round { model: k.model, booster: bst, body: dart, stats }
}
