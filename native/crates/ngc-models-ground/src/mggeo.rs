//! `game/js/units/armor/mggeo.js`: the vehicle machine guns as geometry, shared by every vehicle that carries one:
//! the M2HB .50 (M113A2 cupola, M35A2 M36 ring mount), the M85 .50 (M60A3 M19 cupola) and the M240 coax's muzzle in
//! its port. Frame: the gun points along -z, x right, y up; the origin is the mount's pivot. Metres.

use ngc_core::three::ObjId;
use ngc_geo::primitives::{BoxParams, CylinderParams, box_geometry_with, cylinder_geometry_with};
use ngc_geo::{BufferGeometry, Model};
use std::f64::consts::PI;

/// mggeo.js `cylZ(r, len, z, r2 = r, x = 0, y = 0, seg = 10)`: r at -z.
fn cyl_z(r: f64, len: f64, z: f64, r2: f64) -> BufferGeometry {
    let mut g = cylinder_geometry_with(CylinderParams {
        radius_top: r2,
        radius_bottom: r,
        height: len,
        radial_segments: 10.0,
        ..Default::default()
    });
    g.rotate_x(PI / 2.0);
    g.translate(0.0, 0.0, z);
    g
}

/// mggeo.js `box(w, h, d, x, y, z)`
fn bx(w: f64, h: f64, d: f64, x: f64, y: f64, z: f64) -> BufferGeometry {
    let mut g = box_geometry_with(BoxParams { width: w, height: h, depth: d, ..Default::default() });
    g.translate(x, y, z);
    g
}

/// `M2HB`: length, barrel, the receiver's rear and the muzzle (z).
pub const M2HB_LEN: f64 = 1.654;
pub const M2HB_BARREL: f64 = 1.143;
pub const M2HB_RECV_REAR: f64 = 0.31;
pub const M2HB_MUZZLE: f64 = -1.344;
/// `M85`
pub const M85_LEN: f64 = 1.384;
pub const M85_MUZZLE: f64 = -1.25;

/// The material keys a gun is built with (`mats`): `metal`, `dark` (absent: the metal), `can` (an ammunition box).
#[derive(Clone, Debug, Default)]
pub struct GunMats {
    pub metal: String,
    pub dark: Option<String>,
    pub can: Option<String>,
}

impl GunMats {
    fn dark(&self) -> &str {
        self.dark.as_deref().unwrap_or(&self.metal)
    }
}

/// A built gun: its group (added to `parent` at once: every caller adds it before anything else joins the parent)
/// and the muzzle in the gun frame.
#[derive(Clone, Copy, Debug)]
pub struct Gun {
    pub group: ObjId,
    pub muzzle: [f64; 3],
}

/// `buildM2HB(mats)`: receiver, feed cover, rear sight, charging handle, spade grips, trunnion block, the perforated
/// barrel support with its cooling bands, the heavy barrel, carrying handle, muzzle, front sight; the ammunition can on
/// the left when `mats.can`.
pub fn build_m2hb(md: &mut Model, parent: ObjId, mats: &GunMats) -> Gun {
    let g = md.add_group(parent, "m2hb");
    let (mm, d) = (mats.metal.clone(), mats.dark().to_string());
    md.add_mesh(g, "receiver", bx(0.112, 0.17, 0.48, 0.0, 0.0, 0.05), &mm);
    md.add_mesh(g, "", bx(0.124, 0.03, 0.30, 0.0, 0.1, 0.1), &d);
    md.add_mesh(g, "", bx(0.03, 0.06, 0.03, 0.0, 0.13, 0.18), &d);
    md.add_mesh(g, "", bx(0.025, 0.05, 0.13, 0.07, 0.02, 0.17), &d);
    md.add_mesh(g, "", bx(0.13, 0.12, 0.03, 0.0, -0.01, 0.29), &mm);
    for s in [-1.0, 1.0] {
        md.add_mesh(g, "", bx(0.028, 0.1, 0.05, s * 0.055, -0.01, 0.31), &d);
    }
    md.add_mesh(g, "", bx(0.118, 0.16, 0.06, 0.0, -0.005, -0.2), &mm);
    md.add_mesh(g, "barrelSupport", cyl_z(0.034, 0.24, -0.35, 0.034), &mm);
    for k in 0..4 {
        md.add_mesh(g, "", cyl_z(0.037, 0.018, -0.27 - k as f64 * 0.055, 0.037), &d);
    }
    md.add_mesh(g, "barrel", cyl_z(0.019, 0.88, -0.47 - 0.44, 0.0165), &mm);
    md.add_mesh(g, "", bx(0.03, 0.05, 0.02, 0.0, 0.045, -0.5), &d);
    md.add_mesh(g, "", bx(0.016, 0.02, 0.1, 0.0, 0.075, -0.5), &d);
    md.add_mesh(g, "", cyl_z(0.021, 0.04, M2HB_MUZZLE + 0.02, 0.021), &d);
    md.add_mesh(g, "", bx(0.008, 0.03, 0.01, 0.0, 0.05, -0.46), &d);
    if let Some(can) = &mats.can {
        md.add_mesh(g, "ammoCan", bx(0.11, 0.19, 0.3, -0.13, -0.03, 0.02), can);
    }
    Gun { group: g, muzzle: [0.0, 0.0, M2HB_MUZZLE] }
}

/// `buildM85(mats)`: the receiver (inside the cupola), the quick-change collar, the barrel and the flash suppressor.
pub fn build_m85(md: &mut Model, parent: ObjId, mats: &GunMats) -> Gun {
    let g = md.add_group(parent, "m85");
    let (mm, d) = (mats.metal.clone(), mats.dark().to_string());
    md.add_mesh(g, "receiver", bx(0.15, 0.17, 0.5, 0.0, 0.0, 0.1), &mm);
    md.add_mesh(g, "", cyl_z(0.032, 0.2, -0.22, 0.032), &d);
    md.add_mesh(g, "barrel", cyl_z(0.02, M85_LEN - 0.48, -0.32 - (M85_LEN - 0.48) / 2.0, 0.018), &mm);
    md.add_mesh(g, "", cyl_z(0.026, 0.1, M85_MUZZLE + 0.05, 0.03), &d);
    Gun { group: g, muzzle: [0.0, 0.0, M85_MUZZLE] }
}

/// `buildCoaxPort(mats)`: the M240 coax's port and the barrel's end.
pub fn build_coax_port(md: &mut Model, parent: ObjId, mats: &GunMats) -> Gun {
    let g = md.add_group(parent, "coaxPort");
    let (mm, d) = (mats.metal.clone(), mats.dark().to_string());
    md.add_mesh(g, "", cyl_z(0.03, 0.12, 0.0, 0.03), &d);
    md.add_mesh(g, "barrel", cyl_z(0.0125, 0.08, -0.08, 0.0125), &mm);
    Gun { group: g, muzzle: [0.0, 0.0, -0.12] }
}
