//! How the AI flies the CH-46: port of `game/js/units/air/rotary/ch46ai.js` (`CH46_AI`, `flyCH46`). The mission
//! profile for [`super::transportai`] and the adapter from its guidance to the tandem's controls: the rotary pilot's
//! loops, the torque held under the transmission limit, hands off on the ground.
//!
//! The JS keeps the torque ceiling on the pilot object (`P.cMax`, undefined until the first flight frame): `c_max`.

use super::ch46::Ch46;
use super::pilot::{Pilot, State, Stick};
use super::rb::clamp;
use super::transportai::{TCmd, TransportOpts};
use crate::min;
use ngc_core::jsmath as m;
use std::f64::consts::PI;

/// `CH46_AI`: cruise 90 kt, ~45 m above the terrain, a 10 deg approach, 1.2 m/s2 deceleration rising to a flare.
pub const CH46_AI: TransportOpts = TransportOpts {
    flare_tilt: Some(0.33),
    flare_a: Some(2.6),
    ..TransportOpts::base(46.0, 1.2, 0.6, 10.0 * PI / 180.0, 18.0, 5.0, 45.0, 18.0, 0.45, 4.0, 6.0, 70.0, 7.0, 2.5)
};

/// `flyCH46(S, P, st, cmd, dt)`: guidance -> controls. Returns the stick (the JS returns `P.ctl` itself, or a fresh
/// object on the ground).
pub fn fly_ch46(s: &Ch46, p: &mut Pilot, c_max: &mut Option<f64>, st: &State, cmd: &TCmd, dt: f64) -> Stick {
    if cmd.ground {
        p.i.lon = 0.0;
        p.i.lat = 0.0;
        p.i.ped = 0.0;
        p.i.th = 0.0;
        p.i.ph = 0.0;
        p.i.coll = cmd.coll_fix.unwrap_or(0.0);
        // the cyclic and pedals wash out from where they were flying instead of snapping to neutral
        let k = m::exp(-dt / 0.8);
        p.ctl.lon *= k;
        p.ctl.lat *= k;
        p.ctl.ped *= k;
        return Stick { coll: cmd.coll_fix.unwrap_or(0.0), lon: p.ctl.lon, lat: p.ctl.lat, ped: p.ctl.ped };
    }
    if s.body.contacts >= 2.0 {
        // light on the wheels: no trim wind-up against the gear, pull pitch smoothly
        p.i.lon = 0.0;
        p.i.lat = 0.0;
        p.i.th = 0.0;
        p.i.ph = 0.0;
        p.i.coll = min(p.i.coll, s.c.coll + 0.04);
    }
    let mut c = p.step(st, dt, &cmd.pilot_cmd());
    // torque limiting: a collective ceiling that follows the rotor power against the transmission limit
    let pw = (s.rf.power + s.ra.power) / s.xmsn;
    let cm = clamp(c_max.unwrap_or(1.0) + (0.96 - pw) * (if pw > 0.96 { 2.5 } else { 0.8 }) * dt, 0.25, 1.0);
    *c_max = Some(cm);
    if c.coll > cm {
        c.coll = cm;
        p.ctl.coll = cm;
        p.i.coll = min(p.i.coll, cm);
    }
    c
}
