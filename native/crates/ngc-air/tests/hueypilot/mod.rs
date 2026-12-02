//! tools/hueypilot.mjs: the UH-1H bench autopilot and its helpers (air, ctl0, state, pilot, fly, trim), shared by
//! hueybench.rs and slingbench.rs.
#![allow(dead_code)]

use ngc_air::huey::{Ctl, Dead, Env, EventKind, HueySim, Mods, uh1h as U};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::cell::Cell;

pub const DT: f64 = 1.0 / 60.0;
pub const G: f64 = 9.81;
pub const NOM: f64 = 3629.0 - U::MASS_OP;
pub fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
pub fn root_deg(coll: f64) -> f64 {
    deg(U::COLL_MIN + U::COLL_SPAN * coll)
}
pub fn tail_deg(ped: f64) -> f64 {
    deg(U::TR_PITCH0 - U::TR_PITCH_K * ped)
}

pub fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| -500.0, water: &|_, _| true, surf_vel: None, mods: None, fuel: None, ext: None }
}
pub fn land() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: &|_, _| false, surf_vel: None, mods: None, fuel: None, ext: None }
}
pub fn with_mods(e: Env<'static>, mods: Mods) -> Env<'static> {
    Env { mods: Some(mods), ..e }
}

/// hueypilot `air(G, { alt, speed, fuel, coll })`
pub fn air(alt: f64, speed: f64) -> HueySim {
    let mut h = HueySim::new(G);
    h.reset(Vector3::new(0.0, alt, 0.0), 0.0, false, 1.0);
    h.vel = Vector3::new(0.0, 0.0, -speed);
    h.fuel_kg = U::FUEL_KG * 100.0 / 100.0;
    h.c.coll = 0.42;
    h
}
pub fn nominal(alt: f64, speed: f64) -> HueySim {
    let mut h = air(alt, speed);
    h.fuel_kg = NOM;
    h
}
/// hueypilot `ctl0()`
pub fn ctl0() -> Ctl {
    Ctl { coll: 0.42, cx: 0.0, cy: 0.0, pedal: -0.25, throttle: 1.0, fuel: true, ..Ctl::default() }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct St {
    pub u: f64,
    pub v: f64,
    pub vz: f64,
    pub pitch: f64,
    pub roll: f64,
    pub hdg: f64,
    pub p: f64,
    pub q: f64,
    pub r: f64,
}
/// hueypilot `state(H)`: body-ish read-outs in the horizontal frame
pub fn state(h: &HueySim) -> St {
    let mut f = h.forward();
    f.y = 0.0;
    let f = f.normalize();
    let r = Vector3::new(-f.z, 0.0, f.x);
    let (pitch, roll, _) = h.attitude();
    St {
        u: h.vel.dot(f),
        v: h.vel.dot(r),
        vz: h.vel.y,
        pitch,
        roll: -roll,
        hdg: h.heading(),
        p: -h.w.z,
        q: h.w.x,
        r: -h.w.y,
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PI {
    pub c: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub th: f64,
    pub ph: f64,
}
/// hueypilot `pilot(o)`: holds a ground speed, a vertical speed (or rotor rpm with the collective), heading, no drift
#[derive(Clone, Debug)]
pub struct Pilot {
    pub v: f64,
    pub vz: f64,
    pub hdg: f64,
    pub i: PI,
    pub rpm_hold: bool,
    pub free_coll: Option<f64>,
    pub wings_level: bool,
    pub ctl: Ctl,
}
#[derive(Default)]
pub struct PO {
    pub v: f64,
    pub c0: Option<f64>,
    pub rpm_hold: bool,
    pub coll: Option<f64>,
}
pub fn pilot(o: PO) -> Pilot {
    Pilot {
        v: o.v,
        vz: 0.0,
        hdg: 0.0,
        i: PI { c: o.c0.unwrap_or(0.42), lon: 0.0, lat: 0.0, ped: -0.25, th: 0.06, ph: 0.0 },
        rpm_hold: o.rpm_hold,
        free_coll: o.coll,
        wings_level: false,
        ctl: ctl0(),
    }
}
impl Pilot {
    pub fn step(&mut self, h: &HueySim, dt: f64) -> Ctl {
        let s = state(h);
        let c = &mut self.ctl;
        let i = &mut self.i;
        i.th = clamp(i.th + (s.u - self.v) * 0.004 * dt, -0.3, 0.3);
        let th_t = clamp(i.th + (s.u - self.v) * 0.02, -0.25, 0.3);
        i.ph = clamp(i.ph - s.v * 0.004 * dt, -0.2, 0.2);
        let ph_t = if self.wings_level { 0.0 } else { clamp(i.ph - s.v * 0.02, -0.3, 0.3) };
        i.lon = clamp(i.lon + (th_t - s.pitch) * 1.2 * dt, -1.0, 1.0);
        i.lat = clamp(i.lat + (ph_t - s.roll) * 1.5 * dt, -1.0, 1.0);
        c.cy = clamp(i.lon + (th_t - s.pitch) * 3.0 - s.q * 1.2, -1.0, 1.0);
        c.cx = clamp(i.lat + (ph_t - s.roll) * 3.0 - s.p * 0.8, -1.0, 1.0);
        let mut dh = self.hdg - s.hdg;
        dh = m::atan2(m::sin(dh), m::cos(dh));
        i.ped = clamp(i.ped + (dh * 1.0 - s.r) * 0.8 * dt, -1.0, 1.0);
        c.pedal = clamp(i.ped + dh * 1.5 - s.r * 1.2, -1.0, 1.0);
        if self.rpm_hold {
            i.c = clamp(i.c + (h.rpm() - 1.0) * 1.5 * dt, 0.0, 1.0);
            c.coll = clamp(i.c + (h.rpm() - 1.0) * 2.0, 0.0, 1.0);
        } else if let Some(fc) = self.free_coll {
            c.coll = fc;
        } else {
            i.c = clamp(i.c + (self.vz - s.vz) * 0.05 * dt, 0.0, 1.0);
            c.coll = clamp(i.c + (self.vz - s.vz) * 0.08, 0.0, 1.0);
        }
        *c
    }
}

/// hueypilot `fly(H, secs, ctlFn, env, each)`: returns H.dead
pub fn fly(
    h: &mut HueySim,
    secs: f64,
    mut ctl: impl FnMut(&HueySim, f64) -> Ctl,
    env: &Env,
    mut each: impl FnMut(&HueySim, f64, Option<EventKind>),
) -> Option<Dead> {
    let mut t = 0.0;
    while t < secs {
        let c = ctl(h, t);
        let e = h.step(DT, &c, env);
        each(h, t, e);
        if h.dead.is_some() {
            return h.dead;
        }
        t += DT;
    }
    None
}
pub fn none(_: &HueySim, _: f64, _: Option<EventKind>) {}

/// hueypilot `trim(H, P, secs, avg, env)`: fly with the autopilot, average the last `avg` seconds
#[derive(Clone, Copy, Debug, Default)]
pub struct Trim {
    pub coll: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub psi: f64,
    pub pitch: f64,
    pub roll: f64,
    pub vz: f64,
    pub u: f64,
    pub v: f64,
    pub rpm: f64,
    pub stall: f64,
    pub r: f64,
}
pub fn trim(h: &mut HueySim, mut step: impl FnMut(&HueySim, f64) -> Ctl, secs: f64, avg: f64, env: &Env) -> Trim {
    let acc = Cell::new(Trim::default());
    let n = Cell::new(0.0);
    fly(
        h,
        secs,
        |h, _| step(h, DT),
        env,
        |h, t, _| {
            if t > secs - avg {
                n.set(n.get() + 1.0);
                let s = state(h);
                let mut a = acc.get();
                a.coll += h.c.coll;
                a.lon += h.c.lon;
                a.lat += h.c.lat;
                a.ped += h.c.ped;
                a.psi += h.torque;
                a.pitch += s.pitch;
                a.roll += s.roll;
                a.vz += h.vel.y;
                a.u += s.u;
                a.v += s.v;
                a.rpm += h.rpm();
                a.stall += h.stall;
                a.r += s.r;
                acc.set(a);
            }
        },
    );
    let (mut a, n) = (acc.get(), n.get());
    for x in [
        &mut a.coll,
        &mut a.lon,
        &mut a.lat,
        &mut a.ped,
        &mut a.psi,
        &mut a.pitch,
        &mut a.roll,
        &mut a.vz,
        &mut a.u,
        &mut a.v,
        &mut a.rpm,
        &mut a.stall,
        &mut a.r,
    ] {
        *x /= n;
    }
    a
}
pub fn trim_p(h: &mut HueySim, p: &mut Pilot, secs: f64, avg: f64, env: &Env) -> Trim {
    trim(h, |h, dt| p.step(h, dt), secs, avg, env)
}

/// hueypilot `air(G, { alt, speed, fuel })` with the fuel given (%).
pub fn air_fuel(alt: f64, speed: f64, fuel: f64) -> HueySim {
    let mut h = HueySim::new(G);
    h.reset(Vector3::new(0.0, alt, 0.0), 0.0, false, 1.0);
    h.vel = Vector3::new(0.0, 0.0, -speed);
    h.fuel_kg = U::FUEL_KG * fuel / 100.0;
    h.c.coll = 0.42;
    h
}
