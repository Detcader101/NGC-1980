//! tools/airbasebench.mjs sections 4 and 5, ported unchanged: a C-130 sortie on the real flight model and the craft's
//! own way home (basecraft.js `homeAutopilot`) from each runway end, and an SR-71 sortie on sr71fm and basesr71.js
//! `sr71Home` from the departure end and the other end. (Sections 1-3 and the slots are the world's and the renderer's:
//! ngc-world has the ground part.) Free runs: the bench's own assertions, the bench's own numbers printed.
//! `cargo test -p ngc-air --test airbasebench -- --nocapture`

use ngc_air::base::home::*;
use ngc_air::c130::{ApCmd, C130, Ctl as CCtl, Env as CEnv};
use ngc_air::sr71::{ApPitch, Chute, Ctl as SCtl, Env as SEnv, ResetOpts, Sr71};
use ngc_core::jsmath as m;
use ngc_world::airbase::{End, airbase, raw_h};

/// (KIAS, where: u, v) at the touchdown.
type Touchdown = (f64, (f64, f64));

fn gy(x: f64, z: f64) -> f64 {
    m::max(raw_h(x, z), 0.0)
}

fn c130_sortie(end_idx: usize, label: &str) -> bool {
    let a = airbase();
    let mut s = C130::new(9.80665);
    let e0 = a.ends[end_idx];
    let (tx, tz) = a.to_w(e0.u + e0.dir * 60.0, 0.0);
    let rwy_yaw = a.yaw_of(e0.dir, 0.0);
    s.reset_ground(tx, a.e, tz, rwy_yaw, true);
    s.fuel = 9000.0;
    s.payload = 2500.0;
    s.flap_sel = 0.5;
    s.flap = 0.5;
    s.trim = 0.08;
    let wa = |_: f64, _: f64| false;
    let env = CEnv { ground_y: &gy, water: Some(&wa), wind: Some((0.0, 0.0)) };
    let (mut t, dt) = (0.0, 1.0 / 60.0);
    let mut phase = "roll";
    let mut liftoff: Option<(f64, f64)> = None;
    let mut hold: Option<(f64, f64)> = None;
    let mut h = HomeState::default();
    let mut max_alt: f64 = 0.0;
    while t < 1200.0 && s.dead.is_none() {
        let c: CCtl;
        if phase == "roll" {
            c = CCtl { pitch: if s.kias > 105.0 { 0.6 } else { 0.0 }, lever: Some([90.0; 4]), ..CCtl::default() };
            if !s.on_ground {
                liftoff = Some(a.to_l(s.pos.x, s.pos.z));
                phase = "climb";
            }
        } else if phase == "climb" {
            let hd = *hold.get_or_insert_with(|| (s.track(), m::max(s.pos.y, gy(s.pos.x, s.pos.z) + 300.0)));
            let ap = s.autopilot(dt, &ApCmd { track: hd.0, alt: hd.1, kias: s.kias, ..ApCmd::default() });
            c = CCtl { lever: Some([90.0; 4]), brake_l: 0.0, brake_r: 0.0, ..ap };
            if t > 20.0 && s.pos.y - a.e > 25.0 {
                phase = "home";
            }
        } else {
            c = home_autopilot(&mut s, &mut h, a, dt, &gy, None);
            if h.rollout && m::hypot2(s.vel.x, s.vel.z) < 0.5 {
                break;
            }
        }
        max_alt = m::max(max_alt, s.pos.y - a.e);
        s.step(dt, &c, &env);
        t += dt;
    }
    let end = a.to_l(s.pos.x, s.pos.z);
    println!(
        "c-130 {label}: lift-off {} m; max {max_alt:.0} m; final {} flare {}; t={t:.0} s; stopped at u={:.0} v={:.1}; {}",
        liftoff.map(|l| format!("{:.0}", (l.0 - (e0.u + e0.dir * 60.0)) * e0.dir)).unwrap_or("-".into()),
        h.final_,
        h.flare,
        end.0,
        end.1,
        s.dead.unwrap_or("")
    );
    let ok1 = liftoff.is_some_and(|l| l.1.abs() < 40.0) && s.dead.is_none();
    let ok2 = h.rollout
        && s.dead.is_none()
        && a.on_runway(s.pos.x, s.pos.z, 0.0)
        && m::hypot2(s.vel.x, s.vel.z) < 0.5
        && end.1.abs() < 25.0;
    println!("{}  {label}: C-130 takes off from the runway", if ok1 { "PASS" } else { "FAIL" });
    println!(
        "{}  {label}: autopilot home - lands on the runway and stops on it ({:.1} m off the centreline)",
        if ok2 { "PASS" } else { "FAIL" },
        end.1
    );
    ok1 && ok2
}

fn sr71_sortie(e0: End, label: &str) -> bool {
    let a = airbase();
    let mut s = Sr71::new(9.80665, 0);
    let wa = |_: f64, _: f64| false;
    let env = SEnv { ground_y: &gy, water: Some(&wa) };
    let (tx, tz) = a.to_w(e0.u + e0.dir * 80.0, 0.0);
    s.reset_ground(tx, a.e, tz, a.yaw_of(e0.dir, 0.0), &ResetOpts::default());
    s.fuel = (if label == "other end" { 45000.0 } else { 64000.0 }) / 2.20462;
    let dt = 1.0 / 60.0;
    let mut h = Sr71HomeState::default();
    let mut c = SCtl { throttle: Some([1.0, 1.0]), ..SCtl::default() };
    let mut t = 0.0;
    let (mut lift, mut td): (Option<f64>, Option<Touchdown>) = (None, None);
    let mut phase = "roll";
    let mut chute = false;
    while t < 1500.0 && s.dead.is_none() {
        c.pitch = 0.0;
        c.roll = 0.0;
        c.yaw = 0.0;
        c.brake_l = 0.0;
        c.brake_r = 0.0;
        if phase == "roll" {
            c.throttle = Some([1.0, 1.0]);
            let att = s.attitude().0;
            if s.kias > 188.0 {
                c.pitch = m::max(-1.0, m::min(1.0, (0.165 - att) * 8.0 - s.w.y * 2.0));
            }
            if !s.on_ground {
                lift = Some(s.kias);
                phase = "climb";
            }
        } else if phase == "climb" {
            c.throttle = Some(if s.keas < 280.0 { [0.85, 0.85] } else { [0.6, 0.6] });
            s.ap.on = true;
            s.ap.pitch = ApPitch::Alt;
            s.ap.alt = a.e + 800.0;
            s.ap.roll_hdg = true;
            s.ap.hdg = a.yaw_of(e0.dir, 0.0);
            if s.pos.y - a.e > 60.0 {
                s.gear_cmd = 0.0;
            }
            if s.pos.y - a.e > 500.0 {
                phase = "home";
            }
        } else {
            let ph = sr71_home(&mut s, &mut h, a, dt, &gy, &mut c, None);
            if ph == "rollout" && td.is_none() {
                td = Some((s.kias, a.to_l(s.pos.x, s.pos.z)));
            }
            if s.chute == Chute::Deployed || s.chute == Chute::Jettisoned {
                chute = true;
            }
            if ph == "rollout" && m::hypot2(s.vel.x, s.vel.z) < 0.5 {
                break;
            }
        }
        let evs = s.step(dt, &c, &env).to_vec();
        for x in &evs {
            if x.e == "touchdown" && td.is_none() && phase == "home" {
                td = Some((x.val3.unwrap(), a.to_l(s.pos.x, s.pos.z)));
            }
        }
        t += dt;
    }
    let end = a.to_l(s.pos.x, s.pos.z);
    let he = h.end.map(|i| a.ends[i]);
    println!(
        "sr-71 {label}: lift-off {} KIAS; home via RWY {}; touchdown {}; chute {chute}; t={t:.0} s; stopped at u={:.0} v={:.1} {}",
        lift.map(|k| format!("{k:.0}")).unwrap_or("-".into()),
        he.map(|e| e.num.to_string()).unwrap_or("-".into()),
        match (td, he) {
            (Some(td), Some(e)) => format!("{:.0} KIAS at {:.0} m past the threshold", td.0, (td.1.0 - e.u) * e.dir),
            _ => "-".into(),
        },
        end.0,
        end.1,
        s.dead.unwrap_or("")
    );
    let ok1 = lift.is_some() && s.dead.is_none();
    let ok2 = td.is_some_and(|td| (td.0 - 160.0).abs() < 25.0)
        && chute
        && s.dead.is_none()
        && a.on_runway(s.pos.x, s.pos.z, 0.0)
        && m::hypot2(s.vel.x, s.vel.z) < 0.5
        && end.1.abs() < 25.0;
    println!("{}  {label}: SR-71 takes off", if ok1 { "PASS" } else { "FAIL" });
    println!(
        "{}  {label}: SR-71 home autopilot - lands, chute, stops on the runway ({:.1} m off)",
        if ok2 { "PASS" } else { "FAIL" },
        end.1
    );
    ok1 && ok2
}

#[test]
fn c130_sorties_from_both_ends() {
    let a = airbase();
    let r0 = c130_sortie(0, &format!("from {}", a.ends[0].num));
    let r1 = c130_sortie(1, &format!("from {}", a.ends[1].num));
    assert!(r0 && r1);
}

#[test]
fn sr71_sorties_from_the_departure_end_and_the_other() {
    let a = airbase();
    let d0 = depart_end(&a.ends, 0.0);
    let r0 = sr71_sortie(a.ends[d0], "departure end");
    let r1 = sr71_sortie(a.ends[if d0 == 0 { 1 } else { 0 }], "other end");
    assert!(r0 && r1);
}
