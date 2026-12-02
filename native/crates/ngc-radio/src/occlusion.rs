//! voice/occlusion.js: actual wall/door leaves and carrier interior boxes; no rendered-geometry raycast.
use ngc_core::{jsmath as m, three::Vector3};
#[derive(Clone, Copy, Debug, Default)]
pub struct Wall {
    pub x: f64,
    pub z: f64,
    pub half_width: f64,
    pub half_length: f64,
    pub y0: f64,
    pub y1: f64,
    pub yaw: f64,
}
/// `bounds=None` is a source near-result without hw (e.g. a round obstacle), not a zero-width wall.
#[derive(Clone, Copy, Debug, Default)]
pub struct Occluder {
    pub bounds: Option<Wall>,
    pub door: bool,
    pub crew: bool,
    pub furniture: bool,
}
pub trait Solid {
    fn near(&mut self, x: f64, z: f64, r: f64) -> Vec<Occluder>;
}
#[derive(Clone, Copy, Debug, Default)]
pub struct CarrierFrame {
    pub position: Vector3,
    pub yaw: f64,
    pub heave: f64,
}
/// Presence means the source carrier has an interior. Read its current boxes on each query (doors move).
pub trait Interior {
    fn frame(&self) -> CarrierFrame;
    fn boxes(&mut self) -> Vec<[f64; 6]>;
}
fn or_zero(x: f64) -> f64 {
    if x == 0.0 || x.is_nan() { 0.0 } else { x }
}
pub fn crosses_box(a: Vector3, b: Vector3, p: &Wall) -> bool {
    let c = m::cos(or_zero(p.yaw));
    let s = m::sin(or_zero(p.yaw));
    let ax = (a.x - p.x) * c - (a.z - p.z) * s;
    let az = (a.x - p.x) * s + (a.z - p.z) * c;
    let bx = (b.x - p.x) * c - (b.z - p.z) * s;
    let bz = (b.x - p.x) * s + (b.z - p.z) * c;
    let mut enter = 0.015;
    let mut leave = 0.985;
    for (v, d, lo, hi) in [
        (ax, bx - ax, -p.half_width, p.half_width),
        (az, bz - az, -p.half_length, p.half_length),
        (a.y, b.y - a.y, p.y0, p.y1),
    ] {
        if d.abs() < 1e-7 {
            if v < lo || v > hi {
                return false;
            }
            continue;
        }
        let t0 = (lo - v) / d;
        let t1 = (hi - v) / d;
        enter = m::max(enter, m::min(t0, t1));
        leave = m::min(leave, m::max(t0, t1));
        if enter > leave {
            return false;
        }
    }
    true
}
pub fn wall_between(a: Vector3, b: Vector3, solid: Option<&mut dyn Solid>, carrier: Option<&mut dyn Interior>) -> bool {
    let d = m::hypot2(b.x - a.x, b.z - a.z);
    if let Some(solid) = solid {
        for p in solid.near((a.x + b.x) / 2.0, (a.z + b.z) / 2.0, d / 2.0 + 1.0) {
            let Some(pwall) = p.bounds else { continue };
            if (!p.door && m::max(pwall.half_width, pwall.half_length) < 0.5) || p.crew || p.furniture {
                continue;
            }
            if crosses_box(a, b, &pwall) {
                return true;
            }
        }
    }
    if let Some(carrier) = carrier {
        let frame = carrier.frame();
        if m::hypot2(a.x - frame.position.x, a.z - frame.position.z) < 300.0 {
            let c = m::cos(frame.yaw);
            let s = m::sin(frame.yaw);
            let y = frame.position.y + or_zero(frame.heave);
            let local = |p: Vector3| {
                Vector3::new(
                    (p.x - frame.position.x) * c - (p.z - frame.position.z) * s,
                    p.y - y,
                    (p.x - frame.position.x) * s + (p.z - frame.position.z) * c,
                )
            };
            let aa = local(a);
            let bb = local(b);
            for q in carrier.boxes() {
                if m::max(q[1] - q[0], q[3] - q[2]) < 0.6 {
                    continue;
                }
                if crosses_box(
                    aa,
                    bb,
                    &Wall {
                        x: (q[0] + q[1]) / 2.0,
                        z: (q[2] + q[3]) / 2.0,
                        half_width: (q[1] - q[0]) / 2.0,
                        half_length: (q[3] - q[2]) / 2.0,
                        y0: q[4],
                        y1: q[5],
                        yaw: 0.0,
                    },
                ) {
                    return true;
                }
            }
        }
    }
    false
}
