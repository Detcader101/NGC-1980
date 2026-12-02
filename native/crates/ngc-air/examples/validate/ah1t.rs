//! AH-1T SeaCobra rows (`ngc_air::ah1t`, a native unit: one model column). Sources (native/tools/flightdata/
//! SOURCES.md):
//! - N: NAVAIR 01-H1AAB-1, NATOPS Flight Manual Navy Model AH-1T (TOW) Helicopter (1983, change 1), Section XI
//!   performance data (charts dated 1 August 1978, data basis: flight test); the printed examples are quoted, the
//!   chart values marked "read" are read off the page image by pixel (fig. 11-13 sheet 4, archive.org leaf 315).
//! - The limits and the flight characteristics of sections I, III and IV.
//!
//! Every row is flown in the model by the bench autopilot below (a twin of tools/hueypilot.mjs's, on `Ah1tSim`):
//! level points trimmed for 40 s and the last 8 s averaged; speeds at a published torque found between trimmed
//! points; climbs flown at the published power with the air of the height reached.
use crate::{Row, Tol};
use ngc_air::ah1t::{self, Ah1tSim, Q_NM_100, Stores, Tune, fig as U};
use ngc_air::huey::{Air, Ctl, Env};
use ngc_core::three::Vector3;

const KT: f64 = 1.0 / 1.94384;
const FT: f64 = 0.3048;
pub const DT: f64 = 1.0 / 60.0;

pub fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| -3000.0, water: &|_, _| true, surf_vel: None, mods: None, fuel: None, ext: None }
}
pub fn sim(pa_ft: f64, oat_c: f64, stores: Stores, gw_lb: f64, speed: f64) -> Ah1tSim {
    let mut h = Ah1tSim::new(9.81, tune(Air::isa(pa_ft, oat_c), stores));
    h.set_gross_lb(gw_lb);
    h.reset(Vector3::new(0.0, 0.0, 0.0), 0.0, false, 1.0);
    h.vel = Vector3::new(0.0, 0.0, -speed);
    // start near the trim attitude (she flies nose-low at speed): the autopilot is gentle
    let th = -5.0f64.to_radians() * (speed / 62.8).powi(2);
    h.q =
        ngc_core::three::Quaternion::from_euler(ngc_core::three::Euler::new(th, 0.0, 0.0, ngc_core::three::Order::YXZ));
    h
}
/// The model the bench validates; FIT=cd0=..,mdd=..,mk=..,fc=..,ft=.. tries a candidate (the fits in the findings).
pub fn tune(air: Air, stores: Stores) -> Tune {
    let mut t = Tune::new(air, stores);
    if let Ok(v) = std::env::var("FIT") {
        for kv in v.split(',') {
            let mut it = kv.split('=');
            let (k, x) = (it.next().unwrap_or(""), it.next().and_then(|x| x.parse::<f64>().ok()).unwrap_or(f64::NAN));
            match k {
                "cd0" => t.cd0 = x,
                "mdd" => t.mach_dd = x,
                "mk" => t.mach_k = x,
                "fc" => t.f_clean = x,
                "ft" => t.f_tow = x,
                _ => {}
            }
        }
    }
    t
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    v.max(a).min(b)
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
/// hueypilot `state(H)`'s twin.
pub fn state(h: &Ah1tSim) -> St {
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

const RPM_K: [f64; 2] = [0.5, 1.0];
const BALL_K: f64 = -0.05;
/// What the collective holds.
#[derive(Clone, Copy, Debug)]
pub enum Coll {
    /// a vertical speed (m/s)
    Vz(f64),
    /// a torque (%Q)
    Torque(f64),
    /// rotor speed (Nr / 100 %), the throttles cut (autorotation)
    Rpm(f64),
    Fixed(f64),
}
/// hueypilot `pilot(o)`'s twin: holds a ground speed, heading (or a bank, the pedals then cancelling the sideslip)
/// and no drift; the collective as `Coll`.
pub struct Pilot {
    pub v: f64,
    pub hdg: f64,
    pub bank: Option<f64>,
    pub coll: Coll,
    i: [f64; 6],
    pub ctl: Ctl,
    vel0: Option<Vector3>,
}
impl Pilot {
    pub fn new(v: f64, coll: Coll) -> Pilot {
        Pilot {
            v,
            hdg: 0.0,
            bank: None,
            coll,
            i: [0.45, 0.0, 0.0, -0.2, 0.0, 0.0],
            ctl: Ctl { coll: 0.45, pedal: -0.2, throttle: 1.0, fuel: true, ..Ctl::default() },
            vel0: None,
        }
    }
    pub fn step(&mut self, h: &Ah1tSim, dt: f64) -> Ctl {
        let s = state(h);
        let c = &mut self.ctl;
        let [ic, ilon, ilat, iped, ith, iph] = &mut self.i;
        *ith = clamp(*ith + (s.u - self.v) * 0.004 * dt, -0.3, 0.3);
        let th_t = clamp(*ith + (s.u - self.v) * 0.02, -0.3, 0.3);
        *iph = clamp(*iph - s.v * 0.004 * dt, -0.2, 0.2);
        let ph_t = self.bank.unwrap_or(clamp(*iph - s.v * 0.02, -0.3, 0.3));
        *ilon = clamp(*ilon + (th_t - s.pitch) * 1.2 * dt, -1.0, 1.0);
        *ilat = clamp(*ilat + (ph_t - s.roll) * 1.5 * dt, -1.0, 1.0);
        c.cy = clamp(*ilon + (th_t - s.pitch) * 2.0 - s.q * 2.5, -1.0, 1.0);
        c.cx = clamp(*ilat + (ph_t - s.roll) * 3.0 - s.p * 0.8, -1.0, 1.0);
        let acc = h.vel.sub(self.vel0.unwrap_or(h.vel)).multiply_scalar(1.0 / dt);
        self.vel0 = Some(h.vel);
        if self.bank.is_some() {
            // balanced flight: the ball centred (no lateral specific force in the body)
            let right = Vector3::new(1.0, 0.0, 0.0).apply_quaternion(h.q);
            let ball = acc.add(Vector3::new(0.0, 9.81, 0.0)).dot(right);
            let b = BALL_K * ball;
            *iped = clamp(*iped + b * 0.8 * dt, -1.0, 1.0);
            c.pedal = clamp(*iped + b, -1.0, 1.0);
        } else {
            let dh = self.hdg - s.hdg;
            let dh = dh.sin().atan2(dh.cos());
            *iped = clamp(*iped + (dh - s.r) * 0.8 * dt, -1.0, 1.0);
            c.pedal = clamp(*iped + dh * 1.5 - s.r * 1.2, -1.0, 1.0);
        }
        c.throttle = 1.0;
        match self.coll {
            Coll::Vz(vz) => {
                *ic = clamp(*ic + (vz - s.vz) * 0.05 * dt, 0.0, 1.0);
                c.coll = clamp(*ic + (vz - s.vz) * 0.08, 0.0, 1.0);
            }
            Coll::Torque(q) => {
                *ic = clamp(*ic + (q - h.torque) * 0.004 * dt, 0.0, 1.0);
                c.coll = clamp(*ic + (q - h.torque) * 0.002, 0.0, 1.0);
            }
            Coll::Rpm(r) => {
                c.throttle = 0.0;
                *ic = clamp(*ic + (h.rpm() - r) * RPM_K[0] * dt, 0.0, 1.0);
                c.coll = clamp(*ic + (h.rpm() - r) * RPM_K[1], 0.0, 1.0);
            }
            Coll::Fixed(x) => c.coll = x,
        }
        *c
    }
}

/// A trimmed point's averages.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pt {
    pub torque: f64,
    pub shp: f64,
    pub ff: f64,
    pub vz: f64,
    pub u: f64,
    pub rpm: f64,
    pub pitch: f64,
    pub roll: f64,
    pub coll: f64,
    pub ped: f64,
    pub turn: f64,
    pub nz: f64,
    pub stall: f64,
}
/// Fly `secs` with the pilot, average the last 8 s. `hold_y`: the height held through the vertical-speed target.
pub fn fly(h: &mut Ah1tSim, p: &mut Pilot, secs: f64, hold_y: bool) -> Pt {
    fly_avg(h, p, secs, hold_y, 8.0)
}
/// As [`fly`], averaging the last `avg` seconds.
pub fn fly_avg(h: &mut Ah1tSim, p: &mut Pilot, secs: f64, hold_y: bool, avg: f64) -> Pt {
    let env = sea();
    let y0 = h.pos.y;
    let mut a = Pt::default();
    let mut n = 0.0;
    let mut t = 0.0;
    let mut psi = 0.0;
    let mut last = h.heading();
    while t < secs {
        if hold_y {
            p.coll = Coll::Vz(clamp((y0 - h.pos.y) * 0.5, -2.0, 2.0));
        }
        let c = p.step(h, DT);
        h.step(DT, &c, &env);
        if std::env::var("TRACE").is_ok() && avg == 40.0 && (t / DT).round() as i64 % 60 == 0 {
            let s = state(h);
            eprintln!(
                "t {t:4.0} u {:5.1} vz {:6.1} pitch {:6.1} roll {:5.1} rpm {:5.3} coll {:4.2} cy {:5.2} ped {:5.2} tx {:6.3} stall {:4.2} nz {:4.2}",
                s.u / KT,
                s.vz,
                ah1t::deg(s.pitch),
                ah1t::deg(s.roll),
                h.rpm(),
                c.coll,
                c.cy,
                c.pedal,
                h.tx,
                h.stall,
                h.nz
            );
        }
        if h.dead.is_some() {
            return Pt { torque: f64::NAN, ..a };
        }
        let hd = h.heading();
        let mut d = hd - last;
        d = d.sin().atan2(d.cos());
        last = hd;
        if t > secs - avg {
            psi += d;
            let s = state(h);
            n += 1.0;
            a.torque += h.torque;
            a.shp += h.q_eng * h.omega / 745.7;
            a.ff += h.fuel_flow * 3600.0 * 2.20462;
            a.vz += h.vel.y;
            a.u += s.u;
            a.rpm += h.rpm();
            a.pitch += ah1t::deg(s.pitch);
            a.roll += ah1t::deg(s.roll);
            a.coll += ah1t::deg(U::COLL_MIN + U::COLL_SPAN * h.c.coll);
            a.ped += h.c.ped;
            a.nz += h.nz;
            a.stall += h.stall;
        }
        t += DT;
    }
    for x in [
        &mut a.torque,
        &mut a.shp,
        &mut a.ff,
        &mut a.vz,
        &mut a.u,
        &mut a.rpm,
        &mut a.pitch,
        &mut a.roll,
        &mut a.coll,
        &mut a.ped,
        &mut a.nz,
        &mut a.stall,
    ] {
        *x /= n;
    }
    a.turn = ah1t::deg(psi) / (n * DT);
    a
}

/// The condition: pressure altitude (ft), OAT (C), stores, gross weight (lb).
#[derive(Clone, Copy, Debug)]
pub struct Cond {
    pub pa: f64,
    pub oat: f64,
    pub st: Stores,
    pub gw: f64,
}
impl Cond {
    pub fn air(&self) -> Air {
        Air::isa(self.pa, self.oat)
    }
    /// KCAS -> KTAS as the manual does it (fig. 11-2: TAS = CAS / sqrt(sigma)).
    pub fn tas(&self, kcas: f64) -> f64 {
        kcas / self.air().sigma().sqrt()
    }
}
/// Level flight at a true airspeed (kt).
pub fn level(k: Cond, ktas: f64) -> Pt {
    let mut h = sim(k.pa, k.oat, k.st, k.gw, ktas * KT);
    let mut p = Pilot::new(ktas * KT, Coll::Vz(0.0));
    fly(&mut h, &mut p, 40.0, true)
}
/// The true airspeed (kt) at which level flight takes `q` %Q, on the fast side of the power curve: trimmed points
/// every 5 kt from 90 kt, the crossing interpolated (a point the rotor cannot hold at 98 % Nr ends the scan).
pub fn speed_at_torque(k: Cond, q: f64) -> f64 {
    let mut prev: Option<(f64, f64)> = None;
    let mut s = 90.0;
    while s <= 200.0 {
        let p = level(k, s);
        if !p.torque.is_finite() || p.rpm < 0.98 {
            return f64::NAN;
        }
        if let Some((s0, q0)) = prev {
            if (q0 - q) * (p.torque - q) <= 0.0 {
                return s0 + (q - q0) / (p.torque - q0) * (s - s0);
            }
        }
        prev = Some((s, p.torque));
        s += 5.0;
    }
    f64::NAN
}
/// The power-required curve: (ktas, shp) every 5 kt.
pub fn power_curve(k: Cond, from: f64, to: f64) -> Vec<(f64, f64)> {
    let mut v = Vec::new();
    let mut s = from;
    while s <= to + 1e-9 {
        v.push((s, level(k, s).shp));
        s += 5.0;
    }
    v
}
/// The speeds (kt) where the curve crosses `shp`: (slow side, fast side).
pub fn crossings(curve: &[(f64, f64)], shp: f64) -> (Option<f64>, Option<f64>) {
    let imin = (0..curve.len()).min_by(|&i, &j| curve[i].1.total_cmp(&curve[j].1)).unwrap_or(0);
    let mut lo = None;
    let mut hi = None;
    for w in curve[..=imin].windows(2) {
        if (w[0].1 - shp) * (w[1].1 - shp) <= 0.0 {
            lo = Some(w[0].0 + (shp - w[0].1) / (w[1].1 - w[0].1) * (w[1].0 - w[0].0));
        }
    }
    for w in curve[imin..].windows(2) {
        if (w[0].1 - shp) * (w[1].1 - shp) <= 0.0 && hi.is_none() {
            hi = Some(w[0].0 + (shp - w[0].1) / (w[1].1 - w[0].1) * (w[1].0 - w[0].0));
        }
    }
    (lo, hi)
}
/// A climb at a calibrated airspeed and a torque, the air following the height (standard day + dt): minutes to reach
/// each of `to_ft`; or, with `ceiling`, the height (ft) where the climb falls to 100 fpm.
pub fn climb(
    gw: f64,
    kcas: f64,
    pa0: f64,
    oat: impl Fn(f64) -> f64,
    q: impl Fn(&Air) -> f64,
    to_ft: &[f64],
) -> Vec<f64> {
    let env = sea();
    let v0 = kcas / Air::isa(pa0, oat(pa0)).sigma().sqrt() * KT;
    let mut h = sim(pa0, oat(pa0), Stores::Tow8, gw, v0);
    let ktas = |h: &Ah1tSim| kcas / h.tune.air.sigma().sqrt();
    // settle in level flight at the climb speed first, then the clock starts with the power applied
    let mut p = Pilot::new(v0, Coll::Vz(0.0));
    let _ = fly(&mut h, &mut p, 20.0, true);
    h.pos.y = 0.0;
    p.coll = Coll::Torque(q(&h.tune.air) / U::SHP_100 * 100.0);
    let mut out = Vec::new();
    let mut t = 0.0;
    let mut k = 0;
    while k < to_ft.len() && t < 1800.0 {
        let ft = pa0 + h.pos.y / FT;
        h.tune.air = Air::isa(ft, oat(ft));
        p.v = ktas(&h) * KT;
        p.coll = Coll::Torque(q(&h.tune.air) / U::SHP_100 * 100.0);
        let c = p.step(&h, DT);
        h.step(DT, &c, &env);
        h.fuel_kg = U::FUEL_KG;
        h.set_gross_lb(gw);
        t += DT;
        if ft >= to_ft[k] {
            out.push(t / 60.0);
            k += 1;
        }
    }
    out
}
/// The service ceiling (ft): the climb rate at the power falls to 100 fpm (a quasi-steady climb at each height).
pub fn ceiling(gw: f64, kcas: f64, oat: f64, q: impl Fn(&Air) -> f64) -> f64 {
    let roc = |ft: f64| {
        let k = Cond { pa: ft, oat, st: Stores::Tow8, gw };
        let mut h = sim(ft, oat, Stores::Tow8, gw, k.tas(kcas) * KT);
        let tq = q(&h.tune.air) / U::SHP_100 * 100.0;
        let mut p = Pilot::new(k.tas(kcas) * KT, Coll::Torque(tq));
        fly(&mut h, &mut p, 40.0, false).vz / FT * 60.0
    };
    let (mut a, mut b) = (6000.0, 18000.0);
    let (mut fa, mut fb) = (roc(a) - 100.0, roc(b) - 100.0);
    for _ in 0..6 {
        let c = clamp(b - fb * (b - a) / (fb - fa), 0.0, 25000.0);
        let fc = roc(c) - 100.0;
        (a, fa, b, fb) = (b, fb, c, fc);
        if fc.abs() < 10.0 {
            break;
        }
    }
    b
}

/// Autorotation: the rate of descent (fpm) and the glide ratio at a KCAS, the collective holding 100 % Nr.
pub fn auto(gw: f64, kcas: f64) -> (f64, f64) {
    let k = Cond { pa: 3000.0, oat: 9.1, st: Stores::Tow8, gw };
    let v = k.tas(kcas) * KT;
    let mut h = sim(k.pa, k.oat, k.st, k.gw, v);
    let mut p = Pilot::new(v, Coll::Rpm(1.0));
    p.i[0] = 0.1;
    // the descent hunts in a long phugoid with the rotor on its pitch stop above ~90 KCAS: 40 s averaged
    let r = fly_avg(&mut h, &mut p, 60.0, false, 40.0);
    (-r.vz / FT * 60.0, r.u / -r.vz)
}

pub fn rows() -> Vec<Row> {
    use Tol::*;
    let mut v = Vec::new();
    const STD4: Cond = Cond { pa: 4000.0, oat: 7.1, st: Stores::Tow8, gw: 12700.0 };
    let n11 = "N fig 11-8 example";
    // ---------------------------------------------------------------- hover (OGE, the examples' helicopter)
    let hov = level(STD4, 0.0);
    v.push(Row::new(
        "hov.oge.4000",
        "hover",
        "hover OGE, 12,700 lb, 4000 ft std: torque",
        81.5,
        "%Q",
        Rel(0.05),
        n11,
        Some(hov.torque),
    ));
    let hw = level(STD4, 10.0);
    v.push(Row::new(
        "hov.hw10.4000",
        "hover",
        "hover OGE, 10 kt headwind, same: torque",
        75.5,
        "%Q",
        Rel(0.05),
        n11,
        Some(hw.torque),
    ));
    v.push(Row::new(
        "hov.hw10.d",
        "hover",
        "torque saved by a 10 kt headwind",
        6.0,
        "%Q",
        Abs(2.5),
        n11,
        Some(hov.torque - hw.torque),
    ));
    v.push(Row::new(
        "hov.ff.4000",
        "hover",
        "hover OGE, same: fuel flow",
        996.0,
        "lb/hr",
        Rel(0.06),
        "N fig 11-16 example",
        Some(hov.ff),
    ));
    // the most weight she hovers OGE with intermediate power at 4000 ft std (the power law is fitted on this)
    let avail = ah1t::power_available_int(&STD4.air());
    let gw_max = {
        // bisection: too heavy when the hover takes more than the power or the rotor droops
        let (mut a, mut b) = (11000.0, 14500.0);
        for _ in 0..10 {
            let c = 0.5 * (a + b);
            let p = level(Cond { gw: c, ..STD4 }, 0.0);
            if p.rpm < 0.98 || !(p.shp < avail) {
                b = c;
            } else {
                a = c;
            }
        }
        0.5 * (a + b)
    };
    v.push(Row::new(
        "hov.gwmax.4000",
        "hover",
        "max gross weight to hover OGE, 4000 ft std, intermediate power (power law fitted here)",
        12700.0,
        "lb",
        Rel(0.04),
        "N fig 11-7 example",
        Some(gw_max),
    ));
    // ---------------------------------------------------------------- engine: power available, fuel flow
    let ma = |pa: f64, oat: f64| ah1t::power_available_mcp(&Air::isa(pa, oat)) / U::SHP_100 * 100.0;
    v.push(Row::new(
        "eng.mcp.4000s",
        "engine",
        "maximum continuous torque available, 4000 ft std (fitted here)",
        70.0,
        "%Q",
        Rel(0.03),
        "N fig 11-5 example",
        Some(ma(4000.0, 7.1)),
    ));
    for (id, pa, q) in [
        ("eng.mcp.0", 0.0, 85.0),
        ("eng.mcp.2000", 2000.0, 82.4),
        ("eng.mcp.4000", 4000.0, 75.3),
        ("eng.mcp.6000", 6000.0, 68.5),
        ("eng.mcp.8000", 8000.0, 61.9),
        ("eng.mcp.10000", 10000.0, 55.6),
        ("eng.mcp.12000", 12000.0, 49.9),
    ] {
        v.push(Row::new(
            id,
            "engine",
            format!("max continuous torque, {pa:.0} ft, 0 C (table, OAT -10..+10 C)"),
            q,
            "%Q",
            Rel(0.04),
            "N fig 11-13 sh 4 table",
            Some(ma(pa, 0.0)),
        ));
    }
    let ffq = |pa: f64, oat: f64, q: f64| 2.0 * ah1t::t400_fuel_lbh(q / 100.0 * U::SHP_100 / 2.0, &Air::isa(pa, oat));
    v.push(Row::new(
        "ff.55.4000",
        "engine",
        "fuel flow at 55 %Q, 4000 ft, 0 C, twin",
        750.0,
        "lb/hr",
        Rel(0.05),
        "N fig 11-6 example",
        Some(ffq(4000.0, 0.0, 55.0)),
    ));
    for (id, pa, q, ff) in [
        ("ff.mcp.0", 0.0, 85.0, 1052.0),
        ("ff.mcp.2000", 2000.0, 82.4, 1019.0),
        ("ff.mcp.4000", 4000.0, 75.3, 934.0),
        ("ff.mcp.8000", 8000.0, 61.9, 787.0),
        ("ff.mcp.12000", 12000.0, 49.9, 653.0),
    ] {
        let fit = if pa == 4000.0 { " (fitted here)" } else { "" };
        v.push(Row::new(
            id,
            "engine",
            format!("fuel flow at max continuous ({q} %Q), {pa:.0} ft, 0 C{fit}"),
            ff,
            "lb/hr",
            Rel(0.05),
            "N fig 11-13 sh 4 table",
            Some(ffq(pa, 0.0, q)),
        ));
    }
    v.push(Row::new(
        "ff.single",
        "engine",
        "single engine: 37 %Q = shp (gauge scale)",
        750.0,
        "shp",
        Rel(0.01),
        "N fig 11-3 example",
        Some(37.0 * U::SHP_PER_PCT_SINGLE),
    ));
    // ---------------------------------------------------------------- level flight
    let c0 = |pa: f64, st: Stores| Cond { pa, oat: 0.0, st, gw: 12700.0 };
    for (id, pa, st, q, kcas, src, note) in [
        ("lvl.mcp.cl.0", 0.0, Stores::Clean, 85.0, 154.0, "N fig 11-13 sh 4 (read)", ""),
        ("lvl.mcp.cl.4000", 4000.0, Stores::Clean, 75.3, 141.0, "N fig 11-13 sh 4 (read)", " (f_clean fitted here)"),
        ("lvl.mcp.cl.8000", 8000.0, Stores::Clean, 61.9, 121.0, "N fig 11-13 sh 4 (read)", ""),
        ("lvl.mcp.tow.4000", 4000.0, Stores::Tow8, 75.3, 131.0, "N fig 11-13 sh 4 example", " (f_tow fitted here)"),
    ] {
        let k = c0(pa, st);
        let cas = speed_at_torque(k, q) * k.air().sigma().sqrt();
        let cfg = if st == Stores::Clean { "clean" } else { "8 TOW" };
        v.push(Row::new(
            id,
            "level",
            format!("max continuous ({q} %Q), {cfg}, 12,700 lb, {pa:.0} ft, 0 C: speed{note}"),
            kcas,
            "KCAS",
            Abs(6.0),
            src,
            Some(cas),
        ));
    }
    let br = level(STD4, STD4.tas(122.0));
    v.push(Row::new(
        "lvl.br.4000",
        "level",
        "best range 122 KCAS, 8 TOW, 12,700 lb, 4000 ft std: torque",
        66.0,
        "%Q",
        Rel(0.07),
        "N fig 11-11 example",
        Some(br.torque),
    ));
    v.push(Row::new(
        "lvl.br.ff",
        "level",
        "same: fuel flow",
        842.0,
        "lb/hr",
        Rel(0.07),
        "N fig 11-11 example",
        Some(br.ff),
    ));
    let en = level(STD4, STD4.tas(70.0));
    v.push(Row::new(
        "lvl.end.4000",
        "level",
        "max endurance 70 KCAS, 12,700 lb, 4000 ft std: torque",
        40.0,
        "%Q",
        Rel(0.08),
        "N fig 11-15 example",
        Some(en.torque),
    ));
    v.push(Row::new(
        "lvl.end.ff",
        "level",
        "same: fuel flow",
        626.0,
        "lb/hr",
        Rel(0.07),
        "N fig 11-15 example",
        Some(en.ff),
    ));
    let curve = power_curve(STD4, 40.0, 110.0);
    let vbe = curve.iter().min_by(|a, b| a.1.total_cmp(&b.1)).map(|p| p.0).unwrap_or(f64::NAN);
    v.push(Row::new(
        "lvl.vbe.4000",
        "level",
        "speed for least power (max endurance), 12,700 lb, 4000 ft std",
        70.0,
        "KCAS",
        Abs(10.0),
        "N fig 11-15 example",
        Some(vbe * STD4.air().sigma().sqrt()),
    ));
    // ---------------------------------------------------------------- one engine
    let se = Cond { pa: 2000.0, oat: 11.0, st: Stores::Tow8, gw: 12000.0 };
    let se_curve = power_curve(se, 20.0, 120.0);
    let se_avail = ah1t::power_available_int(&se.air()) / 2.0;
    let (lo, hi) = crossings(&se_curve, se_avail);
    let sq = se.air().sigma().sqrt();
    v.push(Row::new(
        "se.min",
        "one engine",
        "one engine (intermediate), 12,000 lb, 8 TOW, 2000 ft, +11 C: least speed",
        44.6,
        "KCAS",
        Abs(10.0),
        "N fig 11-24 example",
        lo.map(|x| x * sq),
    ));
    v.push(Row::new(
        "se.max",
        "one engine",
        "same: greatest speed",
        88.1,
        "KCAS",
        Abs(10.0),
        "N fig 11-24 example",
        hi.map(|x| x * sq),
    ));
    // ---------------------------------------------------------------- climb and ceiling (twin, max continuous)
    let mcp = |a: &Air| ah1t::power_available_mcp(a);
    let std_oat = |ft: f64| 15.0 - 1.98 * ft / 1000.0;
    // the climb chart's power is not printed: its times need more than maximum continuous (2667 fpm average to
    // 4000 ft: ~1060 shp spare at 12,700 lb), so intermediate rated power within the 100 %Q five-minute limit
    let int = |a: &Air| ah1t::power_available_int(a).min(U::SHP_100);
    let t = climb(12700.0, 70.0, 0.0, std_oat, int, &[4000.0, 10000.0]);
    v.push(Row::new(
        "clb.0-4000",
        "climb",
        "time to climb SL-4000 ft, 12,700 lb, std, intermediate (<= 100 %Q), 70 KCAS",
        1.5,
        "min",
        Rel(0.2),
        "N fig 11-9 example",
        t.first().copied(),
    ));
    v.push(Row::new(
        "clb.0-10000",
        "climb",
        "time to climb SL-10,000 ft, same",
        5.9,
        "min",
        Rel(0.15),
        "N fig 11-9 example",
        t.get(1).copied(),
    ));
    let ceil = ceiling(13000.0, 70.0, -5.0, mcp);
    v.push(Row::new(
        "clb.ceiling",
        "climb",
        "service ceiling (100 fpm), 13,000 lb, -5 C, max continuous",
        12000.0,
        "ft",
        Abs(1000.0),
        "N fig 11-10 example",
        Some(ceil),
    ));
    // ---------------------------------------------------------------- turn
    let k = Cond { pa: 0.0, oat: 15.0, st: Stores::Tow8, gw: 11000.0 };
    let mut h = sim(k.pa, k.oat, k.st, k.gw, 97.0 * KT);
    let mut p = Pilot::new(97.0 * KT, Coll::Vz(0.0));
    p.bank = Some(15.0f64.to_radians());
    let tr = fly(&mut h, &mut p, 40.0, true);
    v.push(Row::new(
        "turn.97.15",
        "turn",
        "97 KTAS, 15 deg bank, level, balanced: turn rate",
        3.0,
        "deg/s",
        Abs(0.3),
        "N fig 11-26 example",
        Some(tr.turn),
    ));
    // ---------------------------------------------------------------- autorotation and dives
    let mut best_rod = (f64::MAX, f64::NAN);
    let mut best_glide = (0.0, f64::NAN);
    let mut rod80 = f64::NAN;
    let only: Option<i64> = std::env::var("AUTO").ok().and_then(|s| s.parse().ok());
    for kcas in (40..=130).step_by(5) {
        if only.is_some_and(|o| o != kcas) {
            continue;
        }
        let (rod, gl) = auto(11000.0, kcas as f64);
        if std::env::var("AUTO").is_ok() {
            eprintln!("auto {kcas} KCAS: {rod:.0} fpm, glide {gl:.2}");
        }
        if rod < best_rod.0 {
            best_rod = (rod, kcas as f64);
        }
        if gl > best_glide.0 {
            best_glide = (gl, kcas as f64);
        }
        if kcas == 80 {
            rod80 = rod;
        }
    }
    v.push(Row::new(
        "auto.vmin",
        "autorotation",
        "speed for least rate of descent, average weight (11,000 lb)",
        65.0,
        "KIAS",
        Abs(10.0),
        "N 3-16, 5-x",
        Some(best_rod.1),
    ));
    v.push(Row::new(
        "auto.vglide",
        "autorotation",
        "best glide speed, same",
        110.0,
        "KIAS",
        Abs(12.0),
        "N 3-16, 5-x",
        Some(best_glide.1),
    ));
    let _ = rod80;
    // power-off rotor speed with the collective full down at a high weight: the manual warns of an overspeed
    let rpm_hi = {
        let k = Cond { pa: 3000.0, oat: 9.1, st: Stores::Tow8, gw: 13500.0 };
        let mut h = sim(k.pa, k.oat, k.st, k.gw, k.tas(80.0) * KT);
        let mut p = Pilot::new(k.tas(80.0) * KT, Coll::Fixed(0.0));
        p.ctl.throttle = 0.0;
        let env = sea();
        let mut t = 0.0;
        let mut top: f64 = 0.0;
        while t < 30.0 {
            let mut c = p.step(&h, DT);
            c.throttle = 0.0;
            h.step(DT, &c, &env);
            top = top.max(h.rpm());
            t += DT;
        }
        top * 100.0
    };
    v.push(Row::new(
        "auto.overspeed",
        "autorotation",
        "power off, collective full down, 13,500 lb, 80 KCAS: Nr exceeds the 105 % limit",
        105.0,
        "% Nr",
        AtLeast,
        "N 4-9 (gross weight)",
        Some(rpm_hi),
    ));
    // a power dive: above Vh at the same torque the descent grows ~1000 fpm per 10 kt
    let dive = {
        let k = c0(1000.0, Stores::Tow8);
        let k = Cond { oat: 13.0, ..k };
        let q = 84.9;
        let vh = speed_at_torque(k, q);
        let mut h = sim(k.pa, k.oat, k.st, k.gw, (vh + 20.0) * KT);
        let mut p = Pilot::new((vh + 20.0) * KT, Coll::Torque(q));
        let r = fly(&mut h, &mut p, 40.0, false);
        -r.vz / FT * 60.0 / 2.0
    };
    v.push(Row::new(
        "dive.slope",
        "dive",
        "power dive at max continuous, 20 kt above Vh, 12,700 lb, 8 TOW: descent per 10 kt",
        1000.0,
        "fpm",
        Rel(0.3),
        "N 4-x power dives",
        Some(dive),
    ));
    // ---------------------------------------------------------------- load factor: a pull at 120 KIAS, 10,000 lb
    let nz = {
        let k = Cond { pa: 1000.0, oat: 13.0, st: Stores::Tow8, gw: 10000.0 };
        let v0 = k.tas(120.0) * KT;
        let mut h = sim(k.pa, k.oat, k.st, k.gw, v0);
        let mut p = Pilot::new(v0, Coll::Vz(0.0));
        let _ = fly(&mut h, &mut p, 30.0, true);
        let env = sea();
        let mut c = p.ctl;
        let mut top: f64 = 0.0;
        let mut t = 0.0;
        while t < 3.0 {
            c.cy = (p.ctl.cy + 0.6).min(1.0);
            c.coll = (p.ctl.coll + 0.15).min(1.0);
            h.step(DT, &c, &env);
            top = top.max(h.nz);
            t += DT;
        }
        top
    };
    v.push(Row::new(
        "nz.pull.10000",
        "load factor",
        "pull at 120 KIAS, 10,000 lb: 0.6 aft stick + 0.15 collective, 3 s: peak load factor (cleared to 3.5 g)",
        3.5,
        "g",
        AtLeast,
        "N 1-71 fig 1-40",
        Some(nz),
    ));
    let _ = Q_NM_100;
    v
}

/// `validate ah1t-dbg <ktas> [pa] [oat] [gw]`: a level trim's trace every 2 s (for tuning the bench, not a row).
pub fn debug(args: &[String]) {
    let a = |i: usize, d: f64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (kt, pa, oat, gw) = (a(0, 100.0), a(1, 4000.0), a(2, 7.1), a(3, 12700.0));
    let mut h = sim(pa, oat, Stores::Tow8, gw, kt * KT);
    let mut p = Pilot::new(kt * KT, Coll::Vz(0.0));
    let env = sea();
    let mut t = 0.0;
    let mut k = 0;
    while t < 40.0 && h.dead.is_none() {
        p.coll = Coll::Vz(clamp(-h.pos.y * 0.5, -2.0, 2.0));
        let c = p.step(&h, DT);
        h.step(DT, &c, &env);
        if k % 120 == 0 {
            let s = state(&h);
            println!(
                "t {t:5.1} u {:6.1}kt vz {:6.2} y {:7.1} pitch {:6.2} roll {:6.2} hdg {:6.1} q {:5.1}% rpm {:5.3} coll {:4.2} cy {:5.2} cx {:5.2} ped {:5.2} tx {:6.3} ty {:6.3} stall {:4.2} ng {:4.2}/{:4.2}",
                s.u / KT,
                s.vz,
                h.pos.y,
                ah1t::deg(s.pitch),
                ah1t::deg(s.roll),
                ah1t::deg(s.hdg),
                h.torque,
                h.rpm(),
                h.c.coll,
                c.cy,
                c.cx,
                c.pedal,
                h.tx,
                h.ty,
                h.stall,
                h.n1[0],
                h.n1[1]
            );
        }
        k += 1;
        t += DT;
    }
    println!("dead {:?}", h.dead);
}

/// `validate ah1t-curve <pa> <oat> <clean|tow> <gw>`: level trims every 10 kt (tuning aid).
pub fn curve(args: &[String]) {
    let a = |i: usize, d: f64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
    let st = if args.get(2).is_some_and(|s| s == "clean") { Stores::Clean } else { Stores::Tow8 };
    let k = Cond { pa: a(0, 4000.0), oat: a(1, 7.1), st, gw: a(3, 12700.0) };
    let mut s = 0.0;
    while s <= 180.0 {
        let p = level(k, s);
        println!(
            "{s:5.0} KTAS {:5.1} KCAS  torque {:6.2} %Q  shp {:6.0}  rpm {:5.3}  pitch {:6.2}  coll {:5.2}  ped {:5.2}  stall {:4.2}",
            s * k.air().sigma().sqrt(),
            p.torque,
            p.shp,
            p.rpm,
            p.pitch,
            p.coll,
            p.ped,
            p.stall
        );
        s += 10.0;
    }
}
