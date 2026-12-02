//! units/commander/heliai.js: the Huey's AI pilot. When the commander leaves a Huey in the air, the crew flies it
//! home and sets it down on the nearest friendly pad or the ALBATROSS's aft spot, through the real flight model's
//! cyclic, pedals and collective (the node bench pilot's loops: speed -> pitch attitude, drift -> bank, heading ->
//! pedals, vertical speed -> collective) with ground-velocity targets on top, so it can match a moving deck.
//!
//! The flight model is ngc-air's (`huey::HueySim`); the AI reads it through [`HeliView`].

use ngc_core::jsmath::{atan2, cos, hypot2, max, min, sin};
use ngc_core::three::Vector3;

/// `HELI_AI`.
pub const CRUISE: f64 = 26.0;
pub const CRUISE_AGL: f64 = 38.0;
pub const HOVER_H: f64 = 9.0;
pub const APPROACH_R: f64 = 45.0;
pub const SKID: f64 = 1.9;

#[inline]
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    min(b, max(a, v))
}
/// `wrap(a)`: `atan2(sin a, cos a)`.
fn wrap(a: f64) -> f64 {
    atan2(sin(a), cos(a))
}

/// What the AI reads of the flight model.
pub trait HeliView {
    /// `H.forward()`: the nose direction in the world.
    fn forward(&self) -> Vector3;
    /// `H.attitude()`: (pitch, roll + left wing down).
    fn attitude(&self) -> (f64, f64);
    fn heading(&self) -> f64;
    fn pos(&self) -> Vector3;
    fn vel(&self) -> Vector3;
    /// `H.w`: body rates (three axes).
    fn w(&self) -> Vector3;
    fn landed(&self) -> bool;
    /// `H.c`: the applied controls (coll, lon, lat, ped).
    fn applied(&self) -> (f64, f64, f64, f64);
    fn torque(&self) -> f64;
}

impl HeliView for ngc_air::huey::HueySim {
    fn forward(&self) -> Vector3 {
        ngc_air::huey::HueySim::forward(self)
    }
    fn attitude(&self) -> (f64, f64) {
        let (p, r, _) = ngc_air::huey::HueySim::attitude(self);
        (p, r)
    }
    fn heading(&self) -> f64 {
        ngc_air::huey::HueySim::heading(self)
    }
    fn pos(&self) -> Vector3 {
        self.pos
    }
    fn vel(&self) -> Vector3 {
        self.vel
    }
    fn w(&self) -> Vector3 {
        self.w
    }
    fn landed(&self) -> bool {
        self.landed
    }
    fn applied(&self) -> (f64, f64, f64, f64) {
        (self.c.coll, self.c.lon, self.c.lat, self.c.ped)
    }
    fn torque(&self) -> f64 {
        self.torque
    }
}

/// Where to set down (`target()`): the deck / pad surface, its velocity, its heading (`None`: keep), and the
/// airlift's options (`gentle`: a load on the hook; `hover`: hold the skids that far over the spot; `cruise`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeliTarget {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub vx: f64,
    pub vz: f64,
    pub hdg: Option<f64>,
    pub gentle: bool,
    pub hover: Option<f64>,
    pub cruise: Option<f64>,
}

/// `AI.phase`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Off,
    Transit,
    Approach,
    Descend,
    Landed,
}

/// The controls the AI moves (`{ cx, cy, pedal, coll }`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeliCtl {
    pub cx: f64,
    pub cy: f64,
    pub pedal: f64,
    pub coll: f64,
}

/// The loops' integrators (`AI.i`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Integ {
    pub c: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub th: f64,
    pub ph: f64,
}

/// `createHeliAI()`.
#[derive(Clone, Debug, PartialEq)]
pub struct HeliAI {
    pub phase: Phase,
    /// whether a target is set (`AI.target`)
    pub engaged: bool,
    pub t: f64,
    pub i: Integ,
    pub ctl: HeliCtl,
    pub hdg: f64,
    pub err: f64,
}

/// `state(H)`: the bench pilot's read-outs.
struct St {
    fx: f64,
    fz: f64,
    u: f64,
    v: f64,
    vz: f64,
    pitch: f64,
    roll: f64,
    hdg: f64,
    p: f64,
    q: f64,
    r: f64,
}
fn state(h: &dyn HeliView) -> St {
    let mut f = h.forward();
    f.y = 0.0;
    let f = f.normalize();
    let (pitch, roll) = h.attitude();
    let (vel, w) = (h.vel(), h.w());
    St {
        fx: f.x,
        fz: f.z,
        u: vel.x * f.x + vel.z * f.z,
        v: vel.x * -f.z + vel.z * f.x,
        vz: vel.y,
        pitch,
        roll: -roll,
        hdg: h.heading(),
        p: -w.z,
        q: w.x,
        r: -w.y,
    }
}

impl Default for HeliAI {
    fn default() -> Self {
        Self::new()
    }
}

impl HeliAI {
    pub fn new() -> HeliAI {
        HeliAI {
            phase: Phase::Off,
            engaged: false,
            t: 0.0,
            i: Integ { c: 0.42, lon: 0.0, lat: 0.0, ped: -0.25, th: 0.0, ph: 0.0 },
            ctl: HeliCtl::default(),
            hdg: 0.0,
            err: 0.0,
        }
    }

    /// `AI.engage(H, target)`: take over from where the pilot left the controls (no jump in the stick).
    pub fn engage(&mut self, h: &dyn HeliView) {
        self.engaged = true;
        self.phase = if h.landed() { Phase::Landed } else { Phase::Transit };
        self.t = 0.0;
        let s = state(h);
        let (coll, lon, lat, ped) = h.applied();
        self.i.c = coll;
        self.i.lon = lon;
        self.i.lat = lat;
        self.i.ped = ped;
        self.i.th = clamp(s.pitch, -0.2, 0.2);
        self.i.ph = clamp(s.roll, -0.2, 0.2);
        self.hdg = s.hdg;
    }

    /// `AI.off()`.
    pub fn off(&mut self) {
        self.phase = Phase::Off;
        self.engaged = false;
    }

    /// `AI.step(H, dt, env)`: the controls this frame (`None`: off). `target`: what `AI.target()` answers now (`None`:
    /// no target); `ground(x, z)`: the ground / deck / sea under a point.
    pub fn step(
        &mut self,
        h: &dyn HeliView,
        dt: f64,
        target: Option<HeliTarget>,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Option<HeliCtl> {
        if self.phase == Phase::Off {
            return None;
        }
        self.t += dt;
        let tg = if self.engaged { target } else { None };
        if tg.is_none() || self.phase == Phase::Landed || (h.landed() && self.phase == Phase::Descend) {
            // down: collective full down, stick neutral
            self.phase = Phase::Landed;
            let c = &mut self.ctl;
            c.coll = max(0.0, c.coll - 0.8 * dt);
            c.cx = 0.0;
            c.cy = 0.0;
            c.pedal = 0.0;
            return Some(*c);
        }
        let t = tg.unwrap();
        let s = state(h);
        let p = h.pos();
        let (dx, dz) = (t.x - p.x, t.z - p.z);
        let d = hypot2(dx, dz);
        let (tvx, tvz) = (t.vx, t.vz);
        self.err = d;
        // ---- where to go: a ground velocity (world) and a height
        let (wx, wz);
        let mut y_des: Option<f64>;
        let mut vz_max = if t.gentle { 2.5 } else { 4.0 };
        let ar = if t.gentle { APPROACH_R * 2.0 } else { APPROACH_R };
        if self.phase == Phase::Transit {
            let cruise = match t.cruise {
                Some(c) if c != 0.0 && !c.is_nan() => c,
                _ => CRUISE,
            };
            let mut sp = clamp((2.0 * (if t.gentle { 0.45 } else { 0.9 }) * max(0.0, d - 8.0)).sqrt(), 6.0, cruise);
            if t.gentle {
                sp = min(sp, 2.0 + max(0.0, p.y - ground(p.x, p.z) - 16.0) * 0.8);
            } else {
                sp = min(sp, max(0.0, p.y - ground(p.x, p.z) - SKID - 8.0) * 1.2);
            }
            let ux = if d > 0.01 { dx / d } else { 0.0 };
            let uz = if d > 0.01 { dz / d } else { 0.0 };
            wx = tvx + ux * sp;
            wz = tvz + uz * sp;
            // cruise height: over the highest ground along the next ~10 s of the track and over the target
            let mut hi = max(t.y, ground(p.x, p.z));
            for k in [0.25, 0.5, 0.75, 1.0] {
                let l = min(d, sp * 10.0) * k;
                hi = max(hi, ground(p.x + ux * l, p.z + uz * l));
            }
            y_des = Some(hi + CRUISE_AGL + SKID);
            if d < ar {
                self.phase = Phase::Approach;
            }
        } else {
            let sp = min(
                min(d * 0.18, (2.0 * (if t.gentle { 0.35 } else { 0.6 }) * d).sqrt()),
                if t.gentle { 9.0 } else { 7.0 },
            );
            wx = tvx + if d > 0.01 { dx / d * sp } else { 0.0 };
            wz = tvz + if d > 0.01 { dz / d * sp } else { 0.0 };
            let vel = h.vel();
            let rel = hypot2(vel.x - tvx, vel.z - tvz);
            if self.phase == Phase::Approach {
                let yd = max(
                    t.y + if t.gentle { 15.0 } else { HOVER_H },
                    ground(p.x, p.z) + if t.gentle { 13.0 } else { 6.0 },
                ) + SKID;
                y_des = Some(yd);
                if d < 3.5 && rel < 1.5 && (p.y - yd).abs() < 3.0 {
                    self.phase = Phase::Descend;
                }
                if d > ar * 1.6 {
                    self.phase = Phase::Transit;
                }
            } else {
                // descend: straight down, slowing to a gentle touchdown; back up if it drifts off the spot
                let agl = p.y - SKID - t.y;
                y_des = None;
                vz_max = -clamp(agl * 0.35, 0.45, 2.2);
                if let Some(hv) = t.hover {
                    y_des = Some(t.y + hv + SKID);
                    vz_max = 1.5;
                }
                if d > 6.0 {
                    self.phase = Phase::Approach;
                }
            }
        }
        // heading: along the track en route; over the spot the deck's heading (or the one it had)
        if self.phase == Phase::Transit && hypot2(wx - tvx, wz - tvz) > 4.0 {
            self.hdg = atan2(wx - tvx, -(wz - tvz));
        } else if let Some(hd) = t.hdg
            && self.phase != Phase::Transit
        {
            self.hdg = hd;
        }
        // ---- the bench pilot's loops, on body-axis velocity errors
        let i = &mut self.i;
        let c = &mut self.ctl;
        let u_des = wx * s.fx + wz * s.fz;
        let v_des = wx * -s.fz + wz * s.fx;
        i.th = clamp(i.th + (s.u - u_des) * 0.012 * dt, -0.3, 0.3);
        let g = if t.gentle { 0.55 } else { 1.0 };
        let th_t = clamp(i.th + (s.u - u_des) * 0.045, -0.26 * g, 0.3 * g);
        i.ph = clamp(i.ph - (s.v - v_des) * 0.012 * dt, -0.2, 0.2);
        let ph_t = clamp(i.ph - (s.v - v_des) * 0.045, -0.3 * g, 0.3 * g);
        i.lon = clamp(i.lon + (th_t - s.pitch) * 1.2 * dt, -1.0, 1.0);
        i.lat = clamp(i.lat + (ph_t - s.roll) * 1.5 * dt, -1.0, 1.0);
        c.cy = clamp(i.lon + (th_t - s.pitch) * 3.0 - s.q * 1.2, -1.0, 1.0);
        c.cx = clamp(i.lat + (ph_t - s.roll) * 3.0 - s.p * 0.8, -1.0, 1.0);
        let dh = wrap(self.hdg - s.hdg);
        let dhc = clamp(dh, -0.6, 0.6);
        i.ped = clamp(i.ped + (dhc * 1.0 - s.r) * 0.8 * dt, -1.0, 1.0);
        c.pedal = clamp(i.ped + dhc * 1.5 - s.r * 1.2, -1.0, 1.0);
        let mut vz_des = match y_des {
            None => vz_max,
            Some(yd) => clamp((yd - p.y) * 0.45, if t.gentle { -2.0 } else { -3.0 }, vz_max),
        };
        if t.gentle && h.torque() > 49.5 {
            vz_des = min(vz_des, s.vz - (h.torque() - 49.5) * 0.15);
        }
        i.c = clamp(i.c + (vz_des - s.vz) * 0.05 * dt, 0.0, 1.0);
        c.coll = clamp(i.c + (vz_des - s.vz) * 0.08, 0.0, 1.0);
        Some(*c)
    }
}
