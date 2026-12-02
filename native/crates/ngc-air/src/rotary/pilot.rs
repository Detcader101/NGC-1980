//! The AI's hands on a rotorcraft: port of `game/js/units/air/rotary/pilot.js` (`stateOf`, `createPilot`). Guidance
//! gives a world velocity, a vertical speed, a heading; the velocity loop tilts the lift vector (with a learned trim);
//! the attitude loops move the cyclic, the collective holds the vertical speed, the pedals the yaw rate.

use super::rb::{Body, attitude, clamp, wrap};
use crate::max;
use ngc_core::jsmath as m;

/// `stateOf(body)`: what a pilot reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub vx: f64,
    pub vy: f64,
    pub vz: f64,
    /// forward / right ground speed in the heading frame
    pub vf: f64,
    pub vr: f64,
    pub p: f64,
    pub q: f64,
    pub r: f64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}
pub fn state_of(body: &Body) -> State {
    let att = attitude(body.q);
    let y = att.yaw;
    let fx = -m::sin(y);
    let fz = -m::cos(y);
    let (vx, vy, vz) = (body.vel[0], body.vel[1], body.vel[2]);
    State {
        yaw: y,
        pitch: att.pitch,
        roll: att.roll,
        vx,
        vy,
        vz,
        vf: vx * fx + vz * fz,
        vr: vx * -fz + vz * fx,
        p: body.w[0],
        q: body.w[1],
        r: body.w[2],
        x: body.pos[0],
        y: body.pos[1],
        z: body.pos[2],
    }
}

/// The pilot's gains for an airframe (`G`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gains {
    pub kv: f64,
    pub a_max: f64,
    pub tilt: f64,
    pub th: [f64; 3],
    pub ph: [f64; 3],
    pub vz: [f64; 2],
    pub coll0: f64,
    pub psi: [f64; 2],
    pub r: [f64; 2],
    pub trim_i: f64,
    /// `G.lon0 ?? 0`, `G.ped0 ?? 0`, `G.th0 ?? 0`, `G.rate ?? 0.15`
    pub lon0: Option<f64>,
    pub ped0: Option<f64>,
    pub th0: Option<f64>,
    pub rate: Option<f64>,
}
/// `CH46.PILOT`.
pub const CH46_PILOT: Gains = Gains {
    kv: 0.6,
    a_max: 1.8,
    tilt: 0.24,
    th: [3.0, 1.5, 1.2],
    ph: [3.0, 1.5, 0.8],
    vz: [0.08, 0.06],
    coll0: 0.5,
    psi: [0.9, 0.3],
    r: [1.5, 1.0],
    trim_i: 0.004,
    lon0: None,
    ped0: None,
    th0: None,
    rate: None,
};

/// A command (`cmd`); `None` = not given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cmd {
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub vy: Option<f64>,
    pub hdg: Option<f64>,
    pub ax: Option<f64>,
    pub az: Option<f64>,
    pub tilt: Option<f64>,
    pub coll_fix: Option<f64>,
    pub kv: Option<f64>,
    pub a_max: Option<f64>,
    pub pitch: Option<f64>,
    pub roll: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Integrators {
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub coll: f64,
    pub th: f64,
    pub ph: f64,
}
/// The pilot's stick (`ctl`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stick {
    pub coll: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
}
/// `createPilot(G)`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pilot {
    pub g: Gains,
    pub i: Integrators,
    pub ctl: Stick,
    pub th_t: f64,
    pub ph_t: f64,
    pub r_t: f64,
}
impl Pilot {
    pub fn new(g: Gains) -> Pilot {
        Pilot {
            g,
            i: Integrators {
                lon: g.lon0.unwrap_or(0.0),
                lat: 0.0,
                ped: g.ped0.unwrap_or(0.0),
                coll: g.coll0,
                th: g.th0.unwrap_or(0.0),
                ph: 0.0,
            },
            ctl: Stick { coll: g.coll0, lon: 0.0, lat: 0.0, ped: 0.0 },
            th_t: 0.0,
            ph_t: 0.0,
            r_t: 0.0,
        }
    }
    /// `reset(coll)` (the JS default is `G.coll0`).
    pub fn reset(&mut self, coll: f64) {
        let g = self.g;
        self.i = Integrators {
            lon: g.lon0.unwrap_or(0.0),
            lat: 0.0,
            ped: g.ped0.unwrap_or(0.0),
            coll,
            th: g.th0.unwrap_or(0.0),
            ph: 0.0,
        };
        self.ctl.coll = coll;
        self.th_t = 0.0;
        self.ph_t = 0.0;
    }
    /// `step(s, dt, cmd)`.
    pub fn step(&mut self, s: &State, dt: f64, cmd: &Cmd) -> Stick {
        let g = self.g;
        let gr = 9.81;
        let fx = -m::sin(s.yaw);
        let fz = -m::cos(s.yaw);
        let evx = cmd.vx.unwrap_or(0.0) - s.vx;
        let evz = cmd.vz.unwrap_or(0.0) - s.vz;
        let ef = evx * fx + evz * fz;
        let er = evx * -fz + evz * fx;
        let kv = cmd.kv.unwrap_or(g.kv);
        let am = cmd.a_max.unwrap_or(g.a_max);
        let (ax, az) = (cmd.ax.unwrap_or(0.0), cmd.az.unwrap_or(0.0));
        let af = clamp(ef * kv, -am, am) + (ax * fx + az * fz);
        let ar = clamp(er * kv, -am, am) + (ax * -fz + az * fx);
        let tl = cmd.tilt.unwrap_or(g.tilt);
        let tl0 = max(0.25, g.tilt);
        let i = &mut self.i;
        i.th = clamp(i.th - ef * g.trim_i * dt, -tl0, 0.25);
        i.ph = clamp(i.ph + er * g.trim_i * dt, -0.15, 0.15);
        let mut th_t = clamp(i.th - m::atan(af / gr), -tl, tl * 0.8);
        let mut ph_t = clamp(i.ph + m::atan(ar / gr), -tl, tl);
        if let Some(p) = cmd.pitch {
            th_t = p;
        }
        if let Some(r) = cmd.roll {
            ph_t = r;
        }
        let sr = g.rate.unwrap_or(0.15) * dt;
        self.th_t += clamp(th_t - self.th_t, -sr, sr);
        self.ph_t += clamp(ph_t - self.ph_t, -2.0 * sr, 2.0 * sr);
        let eth = self.th_t - s.pitch;
        let eph = self.ph_t - s.roll;
        let i = &mut self.i;
        let c = &mut self.ctl;
        i.lon = clamp(i.lon + eth * g.th[1] * dt, -1.0, 1.0);
        i.lat = clamp(i.lat + eph * g.ph[1] * dt, -1.0, 1.0);
        c.lon = clamp(i.lon + eth * g.th[0] - s.q * g.th[2], -1.0, 1.0);
        c.lat = clamp(i.lat + eph * g.ph[0] - s.p * g.ph[2], -1.0, 1.0);
        let mut r_t = 0.0;
        if let Some(hdg) = cmd.hdg {
            r_t = clamp(-wrap(hdg - s.yaw) * g.psi[0], -g.psi[1], g.psi[1]);
        }
        self.r_t = r_t;
        let er_ = r_t - s.r;
        i.ped = clamp(i.ped + er_ * g.r[1] * dt, -1.0, 1.0);
        c.ped = clamp(i.ped + er_ * g.r[0], -1.0, 1.0);
        if let Some(cf) = cmd.coll_fix {
            c.coll = cf;
            i.coll = cf;
        } else {
            let ev = cmd.vy.unwrap_or(0.0) - s.vy;
            i.coll = clamp(i.coll + ev * g.vz[1] * dt, 0.0, 1.0);
            c.coll = clamp(i.coll + ev * g.vz[0], 0.0, 1.0);
        }
        *c
    }
}
