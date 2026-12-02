//! game/dev/vehicle-ground.js: the wheeled-vehicle test ground (one analytic terrain; the bench's bump course runs on
//! it). A test helper, ported expression by expression.

use ngc_core::jsmath;
use ngc_ground::wheeled::tyre::surf as S;
use ngc_ground::wheeled::vehiclefm::{Env, GroundOut};
use std::f64::consts::PI;

fn sstep(a: f64, b: f64, x: f64) -> f64 {
    let t = jsmath::min(1.0, jsmath::max(0.0, (x - a) / (b - a)));
    t * t * (3.0 - 2.0 * t)
}
fn bx(x: f64, z: f64, x0: f64, x1: f64, z0: f64, z1: f64, f: f64) -> f64 {
    sstep(x0 - f, x0, x) * (1.0 - sstep(x1, x1 + f, x)) * sstep(z0 - f, z0, z) * (1.0 - sstep(z1, z1 + f, z))
}
fn inside(x: f64, z: f64, x0: f64, x1: f64, z0: f64, z1: f64) -> bool {
    x >= x0 && x <= x1 && z >= z0 && z <= z1
}

/// `ZONES.bumps`
pub const BUMPS: (f64, f64) = (-12.5, -30.0);

fn base(x: f64, z: f64) -> f64 {
    0.45 * jsmath::sin(x / 23.0 + 1.0) * jsmath::cos(z / 31.0)
        + 0.22 * jsmath::sin((x + z) / 13.0)
        + 0.12 * jsmath::sin(x / 5.3) * jsmath::sin(z / 6.1)
}
const DIRT: (f64, f64, f64, f64) = (95.0, -70.0, 50.0, 3.5);
const POND: (f64, f64, f64, f64) = (-45.0, 140.0, 26.0, 17.0);
const RAMPS: [(f64, f64, f64); 3] = [(18.0, 26.0, 0.2), (32.0, 40.0, 0.4), (46.0, 54.0, 0.6)];

fn bumps(x: f64, z: f64) -> f64 {
    let e = jsmath::min(x + 16.0, -9.0 - x);
    if e > 0.0 { bumps0(x, z) * jsmath::min(1.0, e / 0.6) } else { 0.0 }
}
fn bumps0(x: f64, z: f64) -> f64 {
    let t = -40.0 - z;
    if t < 0.0 || t > 130.0 || x < -16.0 || x > -9.0 {
        return 0.0;
    }
    let lx = x + 12.5;
    if t < 20.0 {
        return 0.035 * (0.5 + 0.5 * jsmath::cos((t % 0.9) / 0.9 * PI * 2.0));
    }
    if t < 40.0 {
        let k = ((t - 20.0) / 3.0).floor();
        let u = ((t - 20.0) % 3.0) / 3.0;
        let s = if k % 2.0 != 0.0 { 1.0 } else { -1.0 };
        return if lx * s > 0.0 {
            0.15 * jsmath::pow(jsmath::sin(PI * jsmath::min(1.0, u * 2.0)), 2.0) * (if u < 0.5 { 1.0 } else { 0.0 })
        } else {
            0.0
        };
    }
    if t < 64.0 {
        let u = ((t - 40.0) % 4.0) - 2.0;
        return if u.abs() < 0.13 { (0.13 * 0.13 - u * u).sqrt() } else { 0.0 };
    }
    if t < 80.0 {
        let u = ((t - 64.0) % 4.0) - 2.0;
        let d = jsmath::hypot2(u, (lx - (if ((t - 64.0) / 4.0).floor() % 2.0 != 0.0 { 0.7 } else { -0.7 })) * 0.8);
        return if d < 0.6 { -0.18 * (1.0 - jsmath::pow(d / 0.6, 2.0)) } else { 0.0 };
    }
    if t < 100.0 {
        return if t > 84.0 && t < 92.0 { 0.20 } else { 0.0 };
    }
    if t < 130.0 {
        let u = t - 100.0;
        let d = u - 5.0 - lx * 1.2;
        let e = u - 17.0 + lx * 1.2;
        return 0.4 * jsmath::max(0.0, 1.0 - jsmath::pow(d / 2.2, 2.0))
            + 0.4 * jsmath::max(0.0, 1.0 - jsmath::pow(e / 2.2, 2.0));
    }
    0.0
}

/// `heightAt(x, z, out)`: the height, and the surface.
pub fn height_at(x: f64, z: f64) -> (f64, usize) {
    let mut h = base(x, z);
    let mut surf = S::GRASS;
    let dr = jsmath::hypot2(x - DIRT.0, z - DIRT.1);
    let da = jsmath::atan2(z - DIRT.1, x - DIRT.0);
    let ring = 1.0 - sstep(DIRT.3, DIRT.3 + 3.0, (dr - DIRT.2).abs());
    if ring > 0.0 {
        h = h * (1.0 - ring) + ring * (1.8 * jsmath::sin(da * 3.0) + 0.6 * jsmath::sin(da * 7.0));
        if (dr - DIRT.2).abs() < DIRT.3 {
            surf = S::DIRT;
        }
    }
    let sb = bx(x, z, -75.0, -25.0, -70.0, -15.0, 4.0);
    if sb > 0.0 {
        h = h * (1.0 - sb)
            + sb * (0.6 * jsmath::sin(x / 4.5) * jsmath::sin(z / 6.5) + 0.35 * jsmath::sin((x - z) / 3.1) + 0.3);
        if inside(x, z, -75.0, -25.0, -70.0, -15.0) {
            surf = S::SAND;
        }
    }
    let mb = bx(x, z, -75.0, -25.0, 0.0, 40.0, 3.0);
    if mb > 0.0 {
        h = h * (1.0 - mb) + mb * (-0.3 + 0.08 * jsmath::sin(x * 1.3) * jsmath::sin(z * 0.9));
        if inside(x, z, -75.0, -25.0, 0.0, 40.0) {
            surf = S::MUD;
        }
    }
    let ss = bx(x, z, -120.0, -85.0, -60.0, 20.0, 5.0);
    if ss > 0.0 {
        h = h * (1.0 - ss) + ss * ((-85.0 - x) * 0.25 - 2.0);
        if inside(x, z, -120.0, -85.0, -60.0, 20.0) {
            surf = S::GRASS;
        }
    }
    for &(z0, z1, g) in &RAMPS {
        let l = 4.0 / g;
        let x1 = 25.0 + l;
        let x2 = x1 + 6.0;
        let x3 = x2 + l;
        if z >= z0 - 1.0 && z <= z1 + 1.0 && x >= 24.0 && x <= x3 + 1.0 {
            let k = 1.0 - sstep(z1, z1 + 1.0, z) * 1.0 - (1.0 - sstep(z0 - 1.0, z0, z));
            let rh = if x < 25.0 {
                0.0
            } else if x < x1 {
                (x - 25.0) * g
            } else if x < x2 {
                4.0
            } else if x < x3 {
                4.0 - (x - x2) * g
            } else {
                0.0
            };
            h = h * (1.0 - k) + k * rh;
            if z >= z0 && z <= z1 && x >= 25.0 && x <= x3 {
                surf = S::TARMAC;
            }
        }
    }
    let pr = jsmath::hypot2((x - POND.0) / POND.2, (z - POND.1) / POND.3);
    if pr < 1.6 {
        let edge = (pr - 1.0) * jsmath::min(POND.2, POND.3);
        let bed = if edge > 0.0 {
            jsmath::min(edge / 6.0, 0.6)
        } else {
            jsmath::max(-0.5, edge / 6.0) - 1.2 * (1.0 - sstep(0.15, 0.6, pr))
        };
        let k = 1.0 - sstep(1.3, 1.6, pr);
        h = h * (1.0 - k) + k * bed;
        if pr < 1.05 {
            surf = if pr < 0.9 { S::MUD } else { S::DIRT };
        }
    }
    let road = (1.0 - sstep(4.0, 6.0, x.abs())) * (if z > -300.0 && z < 200.0 { 1.0 } else { 0.0 });
    let cross = (1.0 - sstep(4.0, 6.0, (z - 100.0).abs())) * (if x.abs() < 150.0 { 1.0 } else { 0.0 });
    let rk = jsmath::max(road, cross);
    if rk > 0.0 {
        h = h * (1.0 - rk) + rk * (0.02 - 0.0004 * (if x.abs() < 4.0 { x * x } else { jsmath::pow(z - 100.0, 2.0) }));
        if x.abs() < 4.0 && z > -300.0 && z < 200.0 || (z - 100.0).abs() < 4.0 && x.abs() < 150.0 {
            surf = S::TARMAC;
        } else if rk > 0.5 {
            surf = S::DIRT;
        }
    }
    if x > -20.0 && x < -5.0 && z < -30.0 && z > -180.0 {
        let k = sstep(-20.0, -16.0, x)
            * (1.0 - sstep(-9.0, -5.0, x))
            * (1.0 - sstep(-38.0, -30.0, z))
            * sstep(-180.0, -172.0, z);
        h = h * (1.0 - k) + k * (0.02 + bumps(x, z));
        if x > -16.0 && x < -9.0 && z < -38.0 && z > -172.0 {
            surf = S::DIRT;
        }
    }
    (h, surf)
}

/// `makeEnv({ g })`: groundAt + waterAt.
pub struct DevGround {
    pub g: f64,
}
impl Env for DevGround {
    fn g(&self) -> f64 {
        self.g
    }
    fn ground(&mut self, x: f64, z: f64, out: &mut GroundOut) {
        let (h, s) = height_at(x, z);
        out.surf = s;
        let e = 0.06;
        let hx = height_at(x + e, z).0 - height_at(x - e, z).0;
        let hz = height_at(x, z + e).0 - height_at(x, z - e).0;
        let nx = -hx / (2.0 * e);
        let nz = -hz / (2.0 * e);
        let l = jsmath::hypot3(nx, 1.0, nz);
        out.h = h;
        out.nx = nx / l;
        out.ny = 1.0 / l;
        out.nz = nz / l;
        out.vx = 0.0;
        out.vy = 0.0;
        out.vz = 0.0;
    }
    fn has_water(&self) -> bool {
        true
    }
    fn water(&mut self, x: f64, z: f64) -> f64 {
        if jsmath::hypot2((x - POND.0) / POND.2, (z - POND.1) / POND.3) < 1.0 { 0.0 } else { f64::NEG_INFINITY }
    }
}
