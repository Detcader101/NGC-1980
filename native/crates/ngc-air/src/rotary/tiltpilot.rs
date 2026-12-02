//! The AI's hands on a tiltrotor: port of `game/js/units/air/rotary/tiltpilot.js` (`createTiltPilot`, `nacFor`).
//! Helicopter loops (nacelles up), airplane loops (nacelles down), a blend between; the nacelle command follows a
//! schedule of the wanted airspeed held inside the conversion corridor; gear and flaps by airspeed.

use super::mv22::{D2R, Mv22};
use super::pilot::{Gains, State};
use super::rb::{clamp, sstep, wrap};
use crate::max;
use ngc_core::jsmath as m;

const SCHED: [[f64; 2]; 9] = [
    [0.0, 90.0],
    [0.25, 87.0],
    [0.55, 82.0],
    [0.8, 78.0],
    [1.0, 74.0],
    [1.12, 60.0],
    [1.22, 35.0],
    [1.3, 12.0],
    [1.36, 0.0],
];
fn lerp_t(t: &[[f64; 2]], x: f64) -> f64 {
    if x <= t[0][0] {
        return t[0][1];
    }
    for i in 1..t.len() {
        if x <= t[i][0] {
            let [x0, y0] = t[i - 1];
            let [x1, y1] = t[i];
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0);
        }
    }
    t[t.len() - 1][1]
}
/// `nacFor(kt, vs)`: nacelle angle (deg) for a wanted airspeed (kt); the JS default vs is 150.
pub fn nac_for(kt: f64, vs: f64) -> f64 {
    lerp_t(&SCHED, kt / vs)
}

/// The airplane-mode gains (`G.air`, defaulted).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirGains {
    pub kv: f64,
    pub ki: f64,
    pub aoa_i: f64,
    pub kvy: f64,
    pub bank: f64,
    pub kb: f64,
}
pub const AIR_DEFAULT: AirGains = AirGains { kv: 0.05, ki: 0.012, aoa_i: 0.008, kvy: 1.6, bank: 0.55, kb: 1.3 };

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TiltI {
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub tcl: f64,
    pub th: f64,
    pub ph: f64,
    pub aoa: f64,
    pub tcl_a: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TiltCtl {
    pub tcl: f64,
    pub lon: f64,
    pub lat: f64,
    pub ped: f64,
    pub nac: f64,
    pub gear: f64,
    pub flap: f64,
}
/// A command; `None` = not given.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TiltCmd {
    pub vx: Option<f64>,
    pub vz: Option<f64>,
    pub vy: Option<f64>,
    pub hdg: Option<f64>,
    pub ax: Option<f64>,
    pub az: Option<f64>,
    pub nac: Option<f64>,
    pub pitch: Option<f64>,
    pub coll_fix: Option<f64>,
    pub gear: Option<f64>,
    pub agl: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct TiltPilot {
    pub g: Gains,
    pub a: AirGains,
    pub i: TiltI,
    pub th_t: f64,
    pub ph_t: f64,
    pub nac_t: f64,
    pub k: f64,
    pub ctl: TiltCtl,
}
impl TiltPilot {
    /// `createTiltPilot(G, sim)` (`G.air` absent: the defaults).
    pub fn new(g: Gains) -> Self {
        TiltPilot {
            g,
            a: AIR_DEFAULT,
            i: TiltI { tcl: g.coll0, aoa: 0.05, tcl_a: 0.5, ..TiltI::default() },
            th_t: 0.0,
            ph_t: 0.0,
            nac_t: 90.0,
            k: 1.0,
            ctl: TiltCtl { tcl: 0.0, lon: 0.0, lat: 0.0, ped: 0.0, nac: 90.0, gear: 1.0, flap: 1.0 },
        }
    }
    /// `reset(tcl)` (the JS default is 0).
    pub fn reset(&mut self, sim: &Mv22, tcl: f64) {
        self.i = TiltI { lon: 0.0, lat: 0.0, ped: 0.0, tcl, th: 0.0, ph: 0.0, aoa: 0.05, tcl_a: tcl };
        self.th_t = 0.0;
        self.ph_t = 0.0;
        self.nac_t = sim.nac / D2R;
    }
    /// `step(s, dt, cmd)`.
    pub fn step(&mut self, s: &State, dt: f64, cmd: &TiltCmd, sim: &Mv22) -> TiltCtl {
        let (g, a) = (self.g, self.a);
        let gr = 9.81;
        let fx = -m::sin(s.yaw);
        let fz = -m::cos(s.yaw);
        let v = m::hypot2(s.vx, s.vz);
        let ias = sim.ias;
        let nac = sim.nac / D2R;
        let vstall = sim.v_stall();
        let evx = cmd.vx.unwrap_or(0.0) - s.vx;
        let evz = cmd.vz.unwrap_or(0.0) - s.vz;
        let ef = evx * fx + evz * fz;
        let er = evx * -fz + evz * fx;
        let (cax, caz) = (cmd.ax.unwrap_or(0.0), cmd.az.unwrap_or(0.0));
        let af = clamp(ef * g.kv, -g.a_max, g.a_max) + (cax * fx + caz * fz);
        let ar = clamp(er * g.kv, -g.a_max, g.a_max) + (cax * -fz + caz * fx);
        // nacelles
        let dec_lead = if ias > 1.15 * vstall { -6.0 } else { -45.0 };
        let want = cmd.nac.unwrap_or_else(|| nac_for(max(0.0, ias + clamp(af * 20.0, dec_lead, 45.0)), vstall));
        let mut lo = 0.0;
        while lo < 90.0 && sim.corridor(lo).min > ias - 8.0 {
            lo += 2.0;
        }
        let mut hi = 97.5;
        while hi > 0.0 && sim.corridor(hi).max < ias + 8.0 {
            hi -= 2.0;
        }
        self.nac_t = clamp(want, lo, max(lo, hi));
        self.ctl.nac = self.nac_t;
        let k = max(sstep(55.0, 85.0, nac), 1.0 - sstep(1.0 * vstall, 1.22 * vstall, ias));
        self.k = k;
        // helicopter
        let kt_ = sstep(70.0, 88.0, nac);
        let tl = 0.06 + (g.tilt - 0.06) * kt_;
        let evy = cmd.vy.unwrap_or(0.0) - s.vy;
        let i = &mut self.i;
        if k >= 0.5 {
            i.th = clamp(
                i.th + (-ef * g.trim_i * kt_ + evy / max(20.0, v) * a.aoa_i * 20.0 * (1.0 - kt_)) * dt,
                -0.25 * kt_ - 0.05,
                0.25 * kt_ + 0.2 * (1.0 - kt_) + 0.06,
            );
            i.ph = clamp(i.ph + er * g.trim_i * dt, -0.15, 0.15);
        }
        let th_h = clamp(
            i.th - m::atan(af / gr) * kt_ + (1.0 - kt_) * a.kvy * evy / max(25.0, v),
            -tl - 0.05 * (1.0 - kt_),
            max(tl * 0.8 + 0.04, i.th + 0.05),
        );
        let ph_h = clamp(i.ph + m::atan(ar / gr), -g.tilt, g.tilt);
        if k >= 0.5 {
            i.tcl = clamp(i.tcl + evy * g.vz[1] * dt, 0.0, 1.0);
        }
        let tcl_h = clamp(i.tcl + evy * g.vz[0], 0.0, 1.0);
        // airplane
        let vd = max(0.0, cmd.vx.unwrap_or(0.0) * fx + cmd.vz.unwrap_or(0.0) * fz);
        let ev = vd - v;
        if k < 0.5 {
            i.tcl_a = clamp(i.tcl_a + ev * a.ki * dt, 0.0, 1.0);
            i.aoa = clamp(i.aoa + evy / max(20.0, v) * a.aoa_i * 20.0 * dt, -0.1, 0.22);
        }
        let tcl_a = clamp(i.tcl_a + ev * a.kv, 0.0, 1.0);
        let gam = m::atan2(cmd.vy.unwrap_or(0.0), max(20.0, v));
        let th_a = clamp(i.aoa + gam + a.kvy * evy / max(25.0, v), -0.3, 0.35);
        let he = wrap(cmd.hdg.unwrap_or(s.yaw) - s.yaw);
        let ph_a = clamp(-he * a.kb, -a.bank, a.bank);
        // bumpless
        let c = &mut self.ctl;
        if k > 0.5 {
            i.tcl_a = c.tcl;
            i.aoa = clamp(s.pitch - gam, -0.1, 0.22);
        } else {
            i.tcl = c.tcl;
            i.th = clamp(s.pitch, -0.25, 0.25);
        }
        // blend, attitude loops
        let sr = g.rate.unwrap_or(0.15) * dt;
        let mut th_t = k * th_h + (1.0 - k) * th_a;
        let ph_t = k * ph_h + (1.0 - k) * ph_a;
        if let Some(p) = cmd.pitch {
            th_t = p;
        }
        self.th_t += clamp(th_t - self.th_t, -sr, sr);
        self.ph_t += clamp(ph_t - self.ph_t, -2.0 * sr, 2.0 * sr);
        let eth = self.th_t - s.pitch;
        let eph = self.ph_t - s.roll;
        i.lon = clamp(i.lon + eth * g.th[1] * dt, -1.0, 1.0);
        i.lat = clamp(i.lat + eph * g.ph[1] * dt, -1.0, 1.0);
        c.lon = clamp(i.lon + eth * g.th[0] - s.q * g.th[2], -1.0, 1.0);
        c.lat = clamp(i.lat + eph * g.ph[0] - s.p * g.ph[2], -1.0, 1.0);
        let r_t = k * clamp(-he * g.psi[0], -g.psi[1], g.psi[1])
            + (1.0 - k) * (-sim.beta * 2.5 + clamp(ph_t * 0.0, 0.0, 0.0));
        let er_ = r_t - s.r * (k + (1.0 - k) * 0.4);
        i.ped = clamp(i.ped + er_ * g.r[1] * dt, -1.0, 1.0);
        c.ped = clamp(i.ped + er_ * g.r[0], -1.0, 1.0);
        c.tcl = match cmd.coll_fix {
            Some(f) => f,
            None => clamp(k * tcl_h + (1.0 - k) * tcl_a, 0.0, 1.0),
        };
        if let Some(gr) = cmd.gear {
            c.gear = gr;
        } else if ias > 75.0 && cmd.agl.unwrap_or(99.0) > 25.0 {
            c.gear = 0.0;
        } else if ias < 55.0 {
            c.gear = 1.0;
        }
        c.flap = if ias > 1.38 * vstall {
            0.0
        } else if ias < 1.28 * vstall {
            1.0
        } else {
            c.flap
        };
        *c
    }
}
