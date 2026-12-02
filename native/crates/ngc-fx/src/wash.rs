//! main.js `updateHeli`, the rotor downwash under the player's Huey (the block after the crash / ditch checks): dust
//! (or spray over water) blown out radially under the disc on the CPU pool, the GPU ring (`fx.downwash`), and over
//! water a ring on the sea every 0.18 s.
//!
//! The program calls [`rotor_wash`] once per frame for the flown Huey while it is alive, after its physics step, with
//! `ngc_air::huey::HueySim`'s state: `pos.x`, `pos.z`, `agl`, `rpm()`, `thrust` (N), and the frame's dt. `wash_t` is
//! main.js's `Z.washT` (start it at 0; the caller keeps it).

use ngc_core::dice::Dice;
use ngc_core::jsmath::{cos, min, sin};

use crate::decals::DecalSpec;
use crate::fx::{Fx, Host};
use crate::pool::Motion;
use crate::{r1, r2};

/// The heli's state the wash reads (main.js `H`, `P = H.pos`).
#[derive(Clone, Copy, Debug)]
pub struct Rotor {
    pub x: f64,
    pub z: f64,
    /// height above the ground or the sea, m
    pub agl: f64,
    /// rotor speed / 100 %
    pub rpm: f64,
    /// rotor thrust, N
    pub thrust: f64,
}

/// The block, as main.js has it. Returns the strength `k` handed to `fx.downwash` (0 when the rotor raises nothing).
pub fn rotor_wash(fx: &mut Fx, d: &mut dyn Dice, host: &dyn Host, h: Rotor, dt: f64, wash_t: &mut f64) -> f64 {
    // the 48 ft disc throws dust (spray) out to a rotor diameter
    if !(h.agl < 20.0 && h.rpm > 0.5 && h.thrust > 8000.0) {
        return 0.0;
    }
    let gy = host.ground_y(h.x, h.z);
    let wet = host.is_water(h.x, h.z);
    let k = (1.0 - h.agl / 20.0) * min(1.0, h.thrust / 40000.0);
    for _ in 0..4 {
        if d.random() < k {
            let a = r1(d, 6.283);
            let sp = r2(d, 10.0, 20.0);
            let rr = r2(d, 2.0, 6.0);
            let pos = [h.x + cos(a) * rr, gy + 0.3, h.z + sin(a) * rr];
            let vy = r2(d, 0.5, 2.5);
            let vel = [cos(a) * sp, vy, sin(a) * sp];
            if wet {
                let life = r2(d, 0.6, 1.1);
                let m = Motion { grav: 2.0, drag: 1.4, wind: 0.3, ..Motion::default() };
                fx.mix.spawn(d, pos, vel, life, 0.7, 3.0, [0.85, 0.92, 0.97, 0.4], m);
            } else {
                let life = r2(d, 0.6, 1.2);
                let m = Motion { grav: 1.5, drag: 1.5, wind: 0.3, ..Motion::default() };
                fx.mix.spawn(d, pos, vel, life, 0.8, 3.4, [0.55, 0.48, 0.36, 0.45], m);
            }
        }
    }
    // RENDERKIT fx: a GPU dust / spray ring under the disc (no-op in the classic build)
    fx.downwash(h.x, gy, h.z, k, wet);
    // `(Z.washT || 0) - dt`: the caller's 0 stands for the JS's undefined
    *wash_t = (if *wash_t != 0.0 && !wash_t.is_nan() { *wash_t } else { 0.0 }) - dt;
    if wet && *wash_t <= 0.0 && k > 0.2 {
        *wash_t = 0.18;
        let ring = DecalSpec {
            x: h.x,
            y: 0.1,
            z: h.z,
            size: 3.0,
            grow: Some(12.0),
            a: Some(0.45 * k),
            life: Some(1.1),
            tile: 1.0,
            pow: Some(1.5),
            ..DecalSpec::default()
        };
        fx.water.add(d, ring);
    }
    k
}
