//! The way home (pure): basecraft.js `homeEnd`, `departEnd`, `homeAutopilot` (the C-130H's HOME mode) and basesr71.js
//! `sr71Home` (the SR-71A's). Golden: tools/golden/air/basehome.mjs; bench: tools/airbasebench.mjs sections 4 and 5
//! (tests/airbasebench.rs).

use super::{BaseLayout, End, ang_diff, clamp, rwy};
use crate::c130::{ApCmd, C130, Ctl as CCtl};
use crate::sr71::{ApPitch, Chute, Ctl as SCtl, Sr71};
use crate::{max, min, truthy};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

/// A "say" hook (`say?.(msg)`), as the JS passes it or not.
pub type Say<'a> = Option<&'a mut dyn FnMut(&str)>;

/// `homeEnd(L, u)`: the end on our side of the field (u: our position along it), unless its approach is over high
/// ground and the other's is clearer. Returns the index into `L.ends`.
pub fn home_end(ends: &[End; 2], u: f64) -> usize {
    let near = if u < 0.0 { 0 } else { 1 };
    let far = if near == 0 { 1 } else { 0 };
    if ends[near].obst > -60.0 && ends[far].obst < ends[near].obst { far } else { near }
}

/// `departEnd(L, u)`: the end whose climb-out goes over the clear approach, else the nearer. Index into `L.ends`.
pub fn depart_end(ends: &[End; 2], u: f64) -> usize {
    let (a, b) = (ends[0], ends[1]);
    let hi = if a.obst > b.obst { 0 } else { 1 };
    let lo = if hi == 0 { 1 } else { 0 };
    if ends[hi].obst > 0.0 && ends[hi].obst - ends[lo].obst > 100.0 {
        hi
    } else if (a.u - u).abs() < (b.u - u).abs() {
        0
    } else {
        1
    }
}

/// The C-130 HOME mode's state (`D.ap = { mode: 'home' }` and what homeAutopilot writes into it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HomeState {
    /// `A.end`: index into `L.ends`, set on the first call.
    pub end: Option<usize>,
    pub final_: bool,
    pub flare: bool,
    pub rollout: bool,
}

/// `homeAutopilot(S, A, L, dt, groundY, say)`: the controls for `S.step`. Writes flaps and gear on the sim and runs its
/// autopilot (whose integrators it moves).
pub fn home_autopilot(
    s: &mut C130,
    a: &mut HomeState,
    l: &dyn BaseLayout,
    dt: f64,
    ground_y: &dyn Fn(f64, f64) -> f64,
    say: Say,
) -> CCtl {
    let (u, v) = l.to_l(s.pos.x, s.pos.z);
    let ends = l.ends();
    let ei = *a.end.get_or_insert_with(|| home_end(&ends, u));
    let e = ends[ei];
    let d = e.dir;
    let along = (u - e.u) * d;
    let agl = s.pos.y - ground_y(s.pos.x, s.pos.z);
    let (mut tgt, alt, kias);
    if !a.final_ {
        let (fx, fz) = l.to_w(e.u - d * 6000.0, 0.0);
        let dist = m::hypot2(fx - s.pos.x, fz - s.pos.z);
        tgt = m::atan2(-(fx - s.pos.x), -(fz - s.pos.z));
        let mut k_ias = 170.0;
        let sp = max(30.0, m::hypot2(s.vel.x, s.vel.z));
        let mut fl = ground_y(s.pos.x, s.pos.z);
        for k in [8.0, 16.0, 30.0, 45.0] {
            fl = max(fl, ground_y(s.pos.x + s.vel.x / sp * k * sp, s.pos.z + s.vel.z / sp * k * sp));
        }
        alt = max(l.e() + 330.0, fl + 160.0);
        if agl < 120.0 && s.vel.y > -1.0 {
            k_ias = 160.0;
            tgt = s.track();
        }
        kias = k_ias;
        if dist < 600.0
            || (along < -2500.0
                && along > -6100.0
                && v.abs() < 300.0
                && ang_diff(s.track(), l.yaw_of(d, 0.0)).abs() < 0.5)
        {
            a.final_ = true;
            if let Some(say) = say {
                say(&format!("C-130: ESTABLISHED ON FINAL, RUNWAY {}", rwy(e.num)));
            }
        }
        s.flap_sel = if dist < 3500.0 {
            0.5
        } else if agl < 120.0 {
            0.5
        } else {
            0.0
        };
        if agl > 40.0 {
            s.gear_cmd = if dist < 3500.0 { 1.0 } else { 0.0 };
        }
    } else {
        let (px, pz) = l.to_w(u + d * 900.0, 0.0);
        tgt = m::atan2(-(px - s.pos.x), -(pz - s.pos.z));
        let to_aim = -(along - 300.0);
        let mut al = l.e() + min(330.0, max(0.0, to_aim) * m::tan(3.0 * PI / 180.0)) + 2.6;
        kias = if to_aim > 4000.0 { 150.0 } else { 122.0 };
        if to_aim > 2500.0 {
            let mut fl: f64 = 0.0;
            for k in [0.0, 400.0, 900.0] {
                let (qx, qz) = l.to_w(u + d * k, v);
                fl = max(fl, ground_y(qx, qz));
            }
            al = max(al, fl + 100.0);
        }
        alt = al;
        s.gear_cmd = 1.0;
        s.flap_sel = if to_aim < 3500.0 { 1.0 } else { 0.5 };
    }
    let mut c = s.autopilot(
        dt,
        &ApCmd {
            track: tgt,
            alt,
            kias,
            vs_max: Some(if a.final_ { 4.0 } else { 6.0 }),
            bank_max: if agl < 150.0 { Some(0.3) } else { None },
            flc: false,
        },
    );
    if a.final_ && agl < 9.0 && along > -400.0 {
        a.flare = true;
    }
    if a.flare {
        c.throttle = Some([0.0; 4]);
        c.pitch = max(c.pitch, 0.12);
        c.roll = clamp(c.roll, -0.3, 0.3);
    }
    if a.flare && s.on_ground {
        a.rollout = true;
    }
    if a.rollout {
        // rudder and nose wheel toward a point 150 m down the centreline (right pedal: heading decreases)
        let (qx, qz) = l.to_w(u + d * 150.0, 0.0);
        let st = clamp(ang_diff(m::atan2(-(qx - s.pos.x), -(qz - s.pos.z)), s.heading()) * 3.0, -1.0, 1.0);
        let gs = m::hypot2(s.vel.x, s.vel.z);
        let lv = if gs > 8.0 { 5.0 } else { 18.0 };
        return CCtl {
            pitch: 0.0,
            roll: 0.0,
            yaw: st,
            tiller: Some(st * 0.3),
            lever: Some([lv; 4]),
            throttle: None,
            brake_l: 1.0,
            brake_r: 1.0,
            trim_rate: 0.0,
        };
    }
    let th = c.throttle.unwrap_or([0.0; 4]);
    CCtl { lever: Some(th.map(|x| 34.0 + x * 56.0)), brake_l: 0.0, brake_r: 0.0, trim_rate: c.trim_rate, ..c }
}

/// `Math.tan(3 * Math.PI / 180)` (basesr71.js `TAN3`).
fn tan3() -> f64 {
    m::tan(3.0 * PI / 180.0)
}

/// The SR-71's way home (`D.home`: the mode's state `H` and the phase the adapter keeps on it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sr71HomeState {
    /// `H.end`: index into `L.ends`.
    pub end: Option<usize>,
    /// `H.thr` (`??=` on the first call).
    pub thr: Option<f64>,
    pub dumping: bool,
    pub final_: bool,
    pub flare: bool,
    pub rollout: bool,
    /// `D.home.phase` (basesr71.js keeps the last return value on the same object).
    pub phase: Option<&'static str>,
}

/// `sr71Home(A, H, L, dt, groundY, c, say)`: writes the controls into `c` and drives `A.ap`; returns the phase
/// ('enroute', 'final', 'flare', 'rollout').
pub fn sr71_home(
    a: &mut Sr71,
    h: &mut Sr71HomeState,
    l: &dyn BaseLayout,
    dt: f64,
    ground_y: &dyn Fn(f64, f64) -> f64,
    c: &mut SCtl,
    mut say: Say,
) -> &'static str {
    let (u, v) = l.to_l(a.pos.x, a.pos.z);
    let ends = l.ends();
    let ei = *h.end.get_or_insert_with(|| home_end(&ends, u));
    let e = ends[ei];
    let d = e.dir;
    let along = (u - e.u) * d;
    let agl = a.pos.y - ground_y(a.pos.x, a.pos.z);
    let gs = m::hypot2(a.vel.x, a.vel.z);
    let trk = if gs > 5.0 { m::atan2(-a.vel.x, -a.vel.z) } else { a.heading() };
    let mut th = c.throttle.unwrap_or([0.0; 2]);
    if h.thr.is_none() {
        h.thr = Some(clamp(if truthy(th[0]) { th[0] } else { 0.5 }, 0.2, 0.66));
    }
    let speed = |h: &mut Sr71HomeState, a: &Sr71, c: &mut SCtl, th: &mut [f64; 2], kt: f64, lo: f64, hi: f64| {
        let t = clamp(h.thr.unwrap() + (kt - a.keas) * 0.0012 * dt * 4.0 - a.vel.y * 0.0005, lo, hi);
        h.thr = Some(t);
        th[0] = t;
        th[1] = t;
        c.throttle = Some(*th);
    };
    if h.rollout || (h.flare && a.on_ground) {
        // ---- rollout: power off, the chute, the brakes, the nose wheel on the centreline
        h.rollout = true;
        a.ap.on = false;
        th = [0.0, 0.0];
        c.throttle = Some(th);
        h.thr = Some(0.0);
        let att = a.attitude();
        c.pitch = clamp((0.0 - att.0) * 1.5, -0.3, 0.3);
        c.roll = 0.0;
        if a.chute == Chute::Stowed && a.kias < 205.0 {
            a.deploy_chute();
        }
        if gs < 3.0 && a.chute == Chute::Deployed {
            a.jettison_chute();
        }
        let (qx, qz) = l.to_w(u + d * 150.0, 0.0);
        c.yaw = clamp(ang_diff(m::atan2(-(qx - a.pos.x), -(qz - a.pos.z)), a.heading()) * 3.0, -1.0, 1.0);
        let b = if a.kias < 80.0 { 1.0 } else { 0.0 };
        c.brake_l = b;
        c.brake_r = b;
        return "rollout";
    }
    if h.flare {
        // ---- flare: her own autopilot holds the landing attitude; the power comes off for 155 KIAS
        let _ = l.to_w(u + d * 400.0, 0.0);
        a.ap.on = true;
        a.ap.pitch = ApPitch::Alt;
        a.ap.alt = a.pos.y - 0.5 / 0.04;
        a.ap.roll_hdg = true;
        // JS defect carried: `A.ap.hdg = Math.atan2(...)` toward the point 400 m down the centreline sits inside the
        // line's comment, so the flare never steers: the heading hold keeps the last final's heading.
        c.pitch = 0.0;
        c.roll = 0.0;
        c.yaw = 0.0;
        speed(h, a, c, &mut th, 157.0, 0.0, 0.55);
        c.brake_l = 0.0;
        c.brake_r = 0.0;
        return "flare";
    }
    // ---- en route / final: the SR-71's own autopilot (altitude hold + heading hold), power for the speed
    let (mut hdg, mut alt, kt);
    let sp = max(30.0, gs);
    let mut fl = ground_y(a.pos.x, a.pos.z);
    for k in [8.0, 16.0, 30.0, 45.0] {
        fl = max(fl, ground_y(a.pos.x + a.vel.x / sp * k * sp, a.pos.z + a.vel.z / sp * k * sp));
    }
    if !h.final_ && a.fuel * 2.20462 > 18000.0 {
        if !h.dumping {
            h.dumping = true;
            if let Some(s) = say.as_mut() {
                s("SR-71: DUMPING FUEL TO LANDING WEIGHT");
            }
        }
        a.fuel = max(15000.0 / 2.20462, a.fuel - 450.0 / 2.20462 * dt);
    }
    if !h.final_ {
        let (fx, fz) = l.to_w(e.u - d * 9000.0, 0.0);
        let dist = m::hypot2(fx - a.pos.x, fz - a.pos.z);
        hdg = m::atan2(-(fx - a.pos.x), -(fz - a.pos.z));
        alt = max(l.e() + 490.0, fl + 250.0);
        kt = if dist < 5000.0 { 200.0 } else { 250.0 };
        if agl < 150.0 && a.vel.y > -2.0 {
            hdg = trk;
            alt = max(alt, a.pos.y + 200.0);
        }
        if agl > 60.0 && a.keas > 230.0 {
            a.gear_cmd = 0.0;
        }
        if dist < 5000.0 && a.keas < 280.0 {
            a.gear_cmd = 1.0;
        }
        if dist < 800.0
            || (along < -3000.0 && along > -9200.0 && v.abs() < 300.0 && ang_diff(trk, l.yaw_of(d, 0.0)).abs() < 0.4)
        {
            h.final_ = true;
            a.gear_cmd = 1.0;
            if let Some(s) = say.as_mut() {
                s(&format!("SR-71: ESTABLISHED ON FINAL, RUNWAY {}", rwy(e.num)));
            }
        }
    } else {
        let (px, pz) = l.to_w(u + d * 1100.0, 0.0);
        hdg = m::atan2(-(px - a.pos.x), -(pz - a.pos.z));
        let to_aim = -(along - 300.0);
        alt = l.e() + min(490.0, max(0.0, to_aim) * tan3()) + 1.95;
        if to_aim > 3000.0 {
            alt = max(alt, fl + 120.0);
        }
        kt = if to_aim > 6000.0 {
            200.0
        } else if to_aim > 1500.0 {
            175.0
        } else {
            165.0
        };
        a.gear_cmd = 1.0;
        if agl < 14.0 && along > -700.0 {
            h.flare = true;
        }
    }
    // the SR-71's altitude hold is a vertical-speed loop: lead it by the glide path's own descent rate
    if h.final_ && alt < a.pos.y + 5.0 {
        alt -= max(0.0, gs * tan3()) / 0.04 * 0.9;
    }
    a.ap.on = true;
    a.ap.pitch = ApPitch::Alt;
    a.ap.alt = alt;
    a.ap.roll_hdg = true;
    a.ap.hdg = hdg;
    c.pitch = 0.0;
    c.roll = 0.0;
    c.yaw = 0.0;
    c.brake_l = 0.0;
    c.brake_r = 0.0;
    speed(h, a, c, &mut th, kt, 0.08, if h.final_ { 0.66 } else { 0.8 });
    if h.final_ { "final" } else { "enroute" }
}
