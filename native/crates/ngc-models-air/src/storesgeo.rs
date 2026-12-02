//! `game/js/units/air/storesgeo.js`: the Hornet's 1980 stores from public-domain references: the AIM-9L Sidewinder
//! (fact-sheet dimensions, planform stations from the US Navy's 1975 side photograph) and the Mk 82 500 lb low-drag
//! bomb (body traced from the USAF fact-sheet side view; the conical fin assembly inferred).
//!
//! Frames: x right, y up, the store's axis along z, nose toward -z. The AIM-9's origin is its mid-length, the Mk 82's
//! the mid-point of its two suspension lugs. Each builder returns `(geometry, key)` pairs; the key names the paint:
//! `body`, `gcs`, `dome`, `yellow`, `brown`, `fin`, `metal`.

use ngc_core::jsmath as m;
use ngc_core::three::Vector2;
use ngc_geo::BufferGeometry;
use ngc_geo::extrude::{ExtrudeOptions, extrude_geometry};
use ngc_geo::path::Shape;
use ngc_geo::primitives::{box_geometry, cylinder_geometry, lathe_geometry};
use std::f64::consts::PI;

/// `lathe(prof, z0, seg = 16)`: a profile [[z, r]...] turned round the z axis.
fn lathe(prof: &[[f64; 2]], z0: f64, seg: f64) -> BufferGeometry {
    let pts: Vec<Vector2> = prof.iter().map(|&[z, r]| Vector2::new(m::max(r, 1e-4), z - z0)).collect();
    let mut g = lathe_geometry(&pts, seg, 0.0, PI * 2.0);
    g.rotate_x(PI / 2.0);
    g
}

/// `fin(plan, t, phi, z0)`: a thin fin from a planform [[z, r]...], t thick, at angle phi round the axis (0 = up).
fn fin(plan: &[[f64; 2]], t: f64, phi: f64, z0: f64) -> BufferGeometry {
    let sh = Shape::from_points(&plan.iter().map(|&[z, r]| Vector2::new(z - z0, r)).collect::<Vec<_>>());
    let mut g =
        extrude_geometry(&[&sh], &ExtrudeOptions { depth: t, bevel_enabled: false, ..ExtrudeOptions::default() });
    g.translate(0.0, 0.0, -t / 2.0);
    g.rotate_y(-PI / 2.0);
    g.rotate_z(phi);
    g
}

/// `X4`: cruciform in X, as hung
fn x4() -> [f64; 4] {
    [1.0, 3.0, 5.0, 7.0].map(|k| k * PI / 4.0)
}

/// `AIM9L`
pub struct Aim9l;
impl Aim9l {
    pub const L: f64 = 2.87;
    pub const R: f64 = 0.0635;
    pub const SPAN: f64 = 0.63;
    pub const CANARD_SPAN: f64 = 0.53;
}

/// `aim9lParts()`
pub fn aim9l_parts() -> Vec<(BufferGeometry, &'static str)> {
    let z0 = Aim9l::L / 2.0;
    let r = Aim9l::R;
    let mut out = Vec::new();
    let band = |a: f64, b: f64| lathe(&[[a, r + 0.0008], [b, r + 0.0008]], z0, 16.0);
    out.push((lathe(&[[0.0, 0.0], [0.012, 0.03], [0.03, 0.047], [0.055, 0.057], [0.08, 0.061]], z0, 16.0), "dome"));
    out.push((lathe(&[[0.08, 0.061], [0.1, r], [0.72, r]], z0, 16.0), "gcs"));
    out.push((lathe(&[[0.72, r], [2.84, r], [2.87, 0.05], [2.87, 0.0]], z0, 16.0), "body"));
    out.push((band(0.76, 0.81), "yellow"));
    out.push((band(1.07, 1.12), "brown"));
    let tip_c = Aim9l::CANARD_SPAN / 2.0;
    for phi in x4() {
        out.push((
            fin(
                &[[0.262, r - 0.005], [0.33, 0.095], [0.49, tip_c], [0.495, tip_c - 0.01], [0.495, r - 0.005]],
                0.006,
                phi,
                z0,
            ),
            "gcs",
        ));
        out.push((
            fin(&[[2.23, r - 0.005], [2.41, 0.315], [2.70, 0.315], [2.77, 0.30], [2.80, r - 0.005]], 0.007, phi, z0),
            "fin",
        ));
        let mut rol = cylinder_geometry(0.042, 0.042, 0.012, 14.0);
        rol.rotate_z(PI / 2.0);
        rol.translate(0.0, 0.29, 2.74 - z0);
        rol.rotate_z(phi);
        out.push((rol, "metal"));
    }
    let mut hb = box_geometry(0.03, 0.03, 0.9);
    hb.translate(0.0, r + 0.012, 1.4 - z0);
    out.push((hb, "metal"));
    out
}

/// `MK82_TRACE`: [fact-sheet image column px, half-height px] from the nose fuze to the fin's base
const MK82_TRACE: [[f64; 2]; 39] = [
    [8.0, 0.0],
    [12.0, 4.5],
    [18.0, 9.0],
    [24.0, 16.5],
    [36.0, 22.0],
    [48.0, 24.5],
    [60.0, 27.0],
    [72.0, 29.0],
    [84.0, 31.0],
    [96.0, 33.0],
    [108.0, 34.5],
    [120.0, 36.0],
    [132.0, 37.5],
    [144.0, 38.5],
    [156.0, 39.5],
    [168.0, 40.5],
    [180.0, 41.5],
    [192.0, 42.0],
    [216.0, 43.0],
    [252.0, 43.0],
    [288.0, 42.5],
    [312.0, 42.5],
    [336.0, 42.0],
    [348.0, 41.5],
    [372.0, 41.0],
    [384.0, 40.0],
    [396.0, 39.5],
    [408.0, 38.5],
    [420.0, 37.5],
    [432.0, 37.0],
    [444.0, 35.5],
    [456.0, 34.5],
    [468.0, 33.0],
    [480.0, 32.0],
    [492.0, 30.5],
    [504.0, 28.0],
    [516.0, 27.0],
    [528.0, 25.5],
    [540.0, 23.5],
];
/// `MKS`: m per px (the 10.75 in body over its 86 px)
const MKS: f64 = 0.273 / 86.0;

/// `MK82`
pub struct Mk82;
impl Mk82 {
    pub const L: f64 = 2.21;
    pub const R: f64 = 0.1365;
    pub const LUGS: [f64; 2] = [0.64, 0.996];
    pub const FIN_SPAN: f64 = 0.38;
}

/// `mk82Parts()`
pub fn mk82_parts() -> Vec<(BufferGeometry, &'static str)> {
    let prof: Vec<[f64; 2]> = MK82_TRACE.iter().map(|&[x, h]| [(x - 8.0) * MKS, h * MKS]).collect();
    let [z_end, r_end] = prof[prof.len() - 1];
    let z0 = (Mk82::LUGS[0] + Mk82::LUGS[1]) / 2.0;
    let mut out = Vec::new();
    out.push((lathe(&prof[0..3], z0, 12.0), "metal"));
    out.push((lathe(&prof[2..], z0, 18.0), "body"));
    out.push((lathe(&[[z_end, r_end], [Mk82::L - 0.01, 0.048], [Mk82::L, 0.0]], z0, 14.0), "fin"));
    for phi in x4() {
        out.push((
            fin(
                &[[1.8, 0.06], [1.95, Mk82::FIN_SPAN / 2.0], [2.2, Mk82::FIN_SPAN / 2.0], [2.2, 0.045]],
                0.006,
                phi,
                z0,
            ),
            "fin",
        ));
    }
    let r = Mk82::R;
    let r_at = |z: f64| {
        for i in 1..prof.len() {
            if prof[i][0] >= z {
                let [za, ra] = prof[i - 1];
                let [zb, rb] = prof[i];
                return ra + (rb - ra) * (z - za) / (zb - za);
            }
        }
        r_end
    };
    for [a, b] in [[0.3, 0.36], [1.42, 1.48]] {
        let pts: Vec<[f64; 2]> =
            [a, a + 0.015, a + 0.03, a + 0.045, b].iter().map(|&z| [z, r_at(z) + 0.0015]).collect();
        out.push((lathe(&pts, z0, 18.0), "yellow"));
    }
    for z in Mk82::LUGS {
        let mut b = box_geometry(0.03, 0.05, 0.05);
        b.translate(0.0, r + 0.02, z - z0);
        out.push((b, "metal"));
    }
    out
}
