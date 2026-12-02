//! tools/sr71bench.mjs ported unchanged: the SR-71A against the SR-71A-1 flight manual and NASA TM-104330: the J58
//! numbers, take-off, level flight on the KEAS / Mach schedule, the climb to Mach 3, Mach 3.2 cruise, full AB against the
//! CIT limit, an inlet unstart and the restart, the landing with the chute, roll and pitch.
//! `cargo test -p ngc-air --test sr71bench -- --nocapture`

use ngc_air::sr71::{
    ApPitch, Cfg, Ctl, Env, FT, KT, LB, Rand, ResetOpts, Sr71, aero, j58, k_eq, spec as P, spike_sched, world_h_of_ft,
};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::three::Vector3;

const DT: f64 = 1.0 / 50.0;
struct T {
    pass: usize,
    fail: Vec<String>,
}
impl T {
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str, tag: &str) {
        let head = format!(
            "{}  {}",
            if ok { "PASS" } else { "FAIL" },
            if tag.is_empty() { name.to_string() } else { format!("[{tag}] {name}") }
        );
        println!("{head:<78} {got}{}", if want.is_empty() { String::new() } else { format!("   (want {want})") });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
}
/// THREE.MathUtils.clamp
fn tclamp(v: f64, lo: f64, hi: f64) -> f64 {
    m::max(lo, m::min(hi, v))
}
fn lbf(n: f64) -> f64 {
    n / 4.44822
}
fn land() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| false) }
}
fn sky() -> Env<'static> {
    Env { ground_y: &|_, _| -1e5, water: Some(&|_, _| false) }
}
fn ctl(thr: f64) -> Ctl {
    Ctl { throttle: Some([thr, thr]), ..Ctl::default() }
}
fn mk() -> Sr71 {
    let mut a = Sr71::new(9.80665, 0);
    a.rand = Rand::Const(1.0); // (no random unstarts in the performance checks: test 7 forces one)
    a
}
fn tas_for(keas: f64, h: f64) -> f64 {
    let rho = 4.9 * m::exp(-h / 6000.0);
    keas / KT * (1.225 / rho).sqrt()
}
/// `air(ft, keas, fuelLb, o)`: trimmed for 1 g; `mach` instead of a KEAS when given
fn air(ft: f64, keas: f64, fuel_lb: f64, mach: Option<f64>, thr: f64) -> Sr71 {
    let mut a = mk();
    let h = world_h_of_ft(ft);
    let sig_r = m::exp(-h / 6000.0);
    let t = 288.15 - 0.0065 * m::min(ft / FT, 11000.0)
        + (if ft / FT > 20000.0 { 0.001 * (ft / FT - 20000.0) } else { 0.0 });
    let a_s = (1.4 * 287.05 * t).sqrt();
    let v = match mach {
        Some(mm) if mm != 0.0 => mm * a_s / k_eq(),
        _ => tas_for(keas, h),
    };
    let mm = v * k_eq() / a_s;
    let q = 0.5 * 4.9 * sig_r * v * v;
    let w = (60000.0 + fuel_lb) / LB * 9.80665;
    let mut al = 0.02;
    for _ in 0..40 {
        let c = aero(al, 0.0, mm, &Cfg::default());
        al += (w / (q * P::S) - c.cl) * 0.2;
        al = m::max(-0.1, m::min(0.4, al));
    }
    a.reset(
        Vector3::new(0.0, h, 0.0),
        0.0,
        v,
        &ResetOpts { fuel: Some(fuel_lb / LB), gear: 0.0, thr, pitch: al, ..ResetOpts::default() },
    );
    a.vel = Vector3::new(0.0, 0.0, -v);
    a.ap.att = al;
    a
}
fn f0(x: f64) -> String {
    format!("{x:.0}")
}

#[test]
fn sr71bench() {
    let mut t = T { pass: 0, fail: vec![] };
    let (landv, skyv) = (land(), sky());
    // ---- 1. the J58 numbers
    {
        let t0 = lbf(j58(1.0, 0.0, 1.0, 0.0));
        let t200 = lbf(j58(1.0, 0.3, 1.0, 200.0));
        let tmil = lbf(j58(0.66, 0.0, 1.0, 0.0));
        let tmin = lbf(j58(0.6601, 0.0, 1.0, 0.0));
        t.check(
            "J58 max AB, SL static, per engine (fig. 1-3, 15 C)",
            (t0 - 25500.0).abs() < 600.0,
            f0(t0) + " lbf",
            "25,500",
            "CONFIRMED",
        );
        t.check(
            "J58 max AB at 200 KIAS, SL (fig. 1-3: ~28,100)",
            (t200 - 28100.0).abs() < 1200.0,
            f0(t200) + " lbf",
            "~28,100",
            "CONFIRMED",
        );
        t.check(
            "minimum AB / max AB at SL (manual: ~85 %)",
            (tmin / t0 - 0.85).abs() < 0.02,
            format!("{:.3}", tmin / t0),
            "0.85",
            "CONFIRMED",
        );
        {
            let sg = m::exp(-world_h_of_ft(80000.0) / 6000.0);
            let r = j58(0.6601, 3.2, sg, 0.0) / j58(1.0, 3.2, sg, 0.0);
            t.check(
                "minimum AB / max AB at altitude (manual: ~55 %)",
                (r - 0.55).abs() < 0.02,
                format!("{r:.3}"),
                "0.55",
                "CONFIRMED",
            );
        }
        t.check(
            "MIL / max AB, SL static (fig. 1-4: ~17,500 lbf at 15 C)",
            (tmil - 17500.0).abs() < 900.0,
            f0(tmil) + " lbf",
            "~17,500",
            "CONFIRMED",
        );
        let sig80 = m::exp(-world_h_of_ft(80000.0) / 6000.0);
        let t32 = lbf(j58(1.0, 3.2, sig80, 0.0));
        t.check(
            "J58 max AB at Mach 3.2 / 80,000 ft, per engine",
            t32 > 8500.0 && t32 < 14000.0,
            f0(t32) + " lbf",
            "8.5-14 k (cruise ~8.5 k needed)",
            "INFERRED",
        );
        t.check(
            "spike: forward below Mach 1.6, 26 in aft at 3.2",
            spike_sched(1.5) == 0.0 && spike_sched(3.2) == 1.0 && (spike_sched(2.4) - 0.5).abs() < 1e-6,
            format!(
                "{} / {} / {}",
                js_num_str(spike_sched(1.5)),
                js_num_str(spike_sched(2.4)),
                js_num_str(spike_sched(3.2))
            ),
            "0 / 0.5 / 1",
            "CONFIRMED",
        );
    }
    // ---- 2. take-off at 125,000 lb (manual: ~210 KIAS, 8-10 deg attitude), full AB from brake release
    {
        let mut a = mk();
        a.reset_ground(0.0, 0.0, 0.0, 0.0, &ResetOpts::default());
        a.fuel = (125000.0 - 60000.0) / LB;
        let (mut tt, x0) = (0.0, a.pos);
        let mut lift: Option<(f64, f64, f64, f64)> = None; // (t, kias, dist, att)
        while tt < 120.0 && a.dead.is_none() {
            let rot = a.kias > 188.0;
            let att = a.attitude().0;
            let pitch = if rot { tclamp((0.165 - att) * 8.0 - a.w.y * 2.0, -1.0, 1.0) } else { 0.0 };
            let air = a.step(DT, &Ctl { pitch, ..ctl(1.0) }, &landv).iter().any(|e| e.e == "airborne");
            tt += DT;
            if lift.is_none() && air {
                lift = Some((tt, a.kias, a.pos.distance_to(x0), att));
            }
            if lift.is_some_and(|l| tt > l.0 + 6.0) {
                break;
            }
        }
        t.check(
            "take-off at 125,000 lb: lift-off KIAS",
            lift.is_some_and(|l| (l.1 - 210.0).abs() < 18.0),
            lift.map_or("no lift-off".into(), |l| f0(l.1) + " KIAS"),
            "~210",
            "CONFIRMED",
        );
        t.check(
            "take-off: attitude at lift-off (manual 8-10 deg)",
            lift.is_some_and(|l| l.3 * 57.3 > 7.0 && l.3 * 57.3 < 12.5),
            lift.map_or("-".into(), |l| format!("{:.1} deg", l.3 * 57.3)),
            "8-10",
            "CONFIRMED",
        );
        if let Some(l) = lift {
            println!("      ground roll {:.0} m world = {:.0} ft real-equivalent, {:.1} s", l.2, l.2 * 4.0 * FT, l.0);
        }
    }
    // ---- 3. trimmed flight and the KEAS / Mach schedule: 400 KEAS at 20,000 ft, Mach 0.9 at 30,000 ft
    for (ft, keas, fuel) in [(20000.0, 400.0, 70000.0), (30000.0, 324.0, 70000.0)] {
        let mut a = air(ft, keas, fuel, None, 0.8);
        a.ap.on = true;
        a.ap.pitch = ApPitch::Alt;
        a.ap.alt = a.pos.y;
        a.ap.roll_hdg = false;
        a.ap.bank = 0.0;
        let (mut thr, mut tt) = (0.6, 0.0);
        let mut sp = vec![];
        while tt < 120.0 {
            thr = tclamp(thr + (keas - a.keas) * 0.0004, 0.0, 1.0);
            a.step(DT, &ctl(thr), &skyv);
            tt += DT;
            if tt > 90.0 {
                sp.push(a.keas);
            }
        }
        let avg = sp.iter().fold(0.0, |s, x| s + x) / sp.len() as f64;
        t.check(
            &format!("level {} ft at {} KEAS: holds (alpha, throttle)", js_num_str(ft), js_num_str(keas)),
            (avg - keas).abs() < 8.0 && (a.alt_ft - ft).abs() < 600.0,
            format!(
                "{} KEAS, {} ft, alpha {:.1} deg, thr {thr:.2}, M {:.2}",
                f0(avg),
                f0(a.alt_ft),
                a.alpha * 57.3,
                a.mach
            ),
            &js_num_str(keas),
            "INFERRED",
        );
    }
    {
        let m09 = || {
            let mut a = air(30000.0, 324.0, 70000.0, None, 0.8);
            a.step(0.02, &ctl(0.5), &sky());
            a.mach
        };
        t.check(
            "Mach 0.9 at 30,000 ft = 324 KEAS (manual)",
            (m09() - 0.9).abs() < 0.03,
            format!("M {:.3}", m09()),
            "M 0.90",
            "CONFIRMED",
        );
    }
    // ---- 4. the climb (TM-104330 fig. 10): Mach 0.75 / 25,000 ft / 140,000 lb on the 450 KEAS schedule to Mach 3 /
    // 70,000 ft: 16-17 min real
    {
        let mut a = air(25000.0, 300.0, 80000.0, None, 0.8);
        a.ap.on = true;
        a.ap.roll_hdg = false;
        a.ap.bank = 0.0;
        let (mut tt, mut phase, mut t_m3) = (0.0, 0, None);
        while tt < 3600.0 && a.dead.is_none() {
            if phase == 0 {
                a.ap.pitch = ApPitch::Mach;
                a.ap.mach = 0.9;
                if a.alt_ft > 33000.0 {
                    phase = 1;
                }
            } else if phase == 1 {
                a.ap.pitch = ApPitch::Keas;
                a.ap.keas = 470.0;
                if a.mach > 1.25 {
                    phase = 2;
                }
            } else {
                a.ap.pitch = ApPitch::Keas;
                a.ap.keas = if a.mach < 2.6 { 450.0 } else { 450.0 - (a.mach - 2.6) * 100.0 };
            }
            a.step(DT, &ctl(1.0), &skyv);
            tt += DT;
            if t_m3.is_none() && a.mach >= 3.0 && a.alt_ft > 66000.0 {
                t_m3 = Some(tt);
                break;
            }
        }
        let fuel = a.fuel * LB;
        t.check(
            "climb Mach 0.75 / 25,000 ft -> Mach 3 / 70,000 ft (world time)",
            t_m3.is_some_and(|x| x / 60.0 / 2.0 > 14.0 && x / 60.0 / 2.0 < 21.0),
            t_m3.map_or(format!("not reached ({:.2}, {} ft)", a.mach, f0(a.alt_ft)), |x| {
                format!("{:.1} min world = {:.1} min real-equivalent", x / 60.0, x / 120.0)
            }),
            "16-17 min real = ~32-34 world (heights at half the vertical speed)",
            "CONFIRMED",
        );
        if t_m3.is_some() {
            t.check(
                "climb fuel used (TM-104330: 140,000 lb start, ~21,400 lb left at M3 with N2O... clean ~ 30-40,000 used)",
                80000.0 - fuel > 20000.0 && 80000.0 - fuel < 45000.0,
                f0(80000.0 - fuel) + " lb",
                "20-45 k",
                "INFERRED",
            );
        }
    }
    // ---- 5. cruise: Mach 3.2 at 80,000 ft (the design point) at partial AB, fuel flow, L/D
    {
        let mut a = air(80000.0, 0.0, 45000.0, Some(3.2), 0.85);
        a.ap.on = true;
        a.ap.pitch = ApPitch::Alt;
        a.ap.alt = a.pos.y;
        a.ap.roll_hdg = false;
        let (mut thr, mut tt, mut ff, mut n) = (0.85, 0.0, 0.0, 0.0);
        while tt < 240.0 {
            thr = tclamp(thr + (3.2 - a.mach) * 0.02, 0.661, 1.0);
            a.step(DT, &ctl(thr), &skyv);
            tt += DT;
            if tt > 180.0 {
                ff += a.eng[0].ff + a.eng[1].ff;
                n += 1.0;
            }
        }
        t.check(
            "cruise Mach 3.2 / 80,000 ft: holds in partial AB",
            (a.mach - 3.2).abs() < 0.05 && thr < 0.999 && (a.alt_ft - 80000.0).abs() < 1500.0,
            format!(
                "M {:.2} thr {thr:.2} alpha {:.1} deg, {} KEAS, CIT {} C",
                a.mach,
                a.alpha * 57.3,
                f0(a.keas),
                f0(a.cit)
            ),
            "partial AB",
            "CONFIRMED",
        );
        t.check(
            "cruise fuel flow (38-44,000 lb/h)",
            ff / n > 32000.0 && ff / n < 48000.0,
            f0(ff / n) + " lb/h",
            "38-44 k",
            "INFERRED",
        );
        t.check(
            "cruise KEAS (manual: 310 min; ~310-350 at 80,000 ft / Mach 3.2)",
            a.keas > 300.0 && a.keas < 360.0,
            f0(a.keas) + " KEAS",
            "310-350",
            "CONFIRMED",
        );
        t.check(
            "CIT at Mach 3.2 below the 427 C limit",
            a.cit < 427.0 && a.cit > 330.0,
            f0(a.cit) + " C",
            "< 427",
            "CONFIRMED",
        );
    }
    // ---- 6. full AB at 80,000 ft: the top speed is set by the CIT limit
    {
        let mut a = air(80000.0, 0.0, 40000.0, Some(3.2), 1.0);
        a.ap.on = true;
        a.ap.pitch = ApPitch::Alt;
        a.ap.alt = a.pos.y;
        let (mut tt, mut cit_t, mut m_max) = (0.0, None, 0.0);
        while tt < 300.0 {
            a.step(DT, &ctl(1.0), &skyv);
            tt += DT;
            m_max = m::max(m_max, a.mach);
            if cit_t.is_none() && a.cit > 427.0 {
                cit_t = Some(tt);
            }
        }
        let dmg = a.eng[0].damaged != 0.0;
        t.check(
            "full AB at 80,000 ft: past Mach 3.3 / CIT 427 C (the limit is the pilot's), thrust runs out by ~3.6; 30 s over the CIT limit damages the engines",
            m_max > 3.3 && m_max < 3.7 && dmg,
            format!(
                "max M {m_max:.2}, CIT {} C{}, {}",
                f0(a.cit),
                cit_t.map_or(String::new(), |x| format!(" (427 at {} s)", f0(x))),
                if dmg { "engine damaged" } else { "engines ok" }
            ),
            "> 3.3",
            "CONFIRMED",
        );
    }
    // ---- 7. an inlet unstart at Mach 3 (left): the nose yaws left hard, the restart brings both inlets back
    {
        let mut a = air(75000.0, 0.0, 45000.0, Some(3.0), 0.9);
        a.ap.on = true;
        a.ap.pitch = ApPitch::Alt;
        a.ap.alt = a.pos.y;
        a.ap.roll_hdg = false;
        let mut tt = 0.0;
        while tt < 10.0 {
            a.step(DT, &ctl(0.9), &skyv);
            tt += DT;
        }
        for e in &mut a.eng {
            e.spike = 1.0 * (3.0 - 1.6) / 1.6;
        }
        a.force_unstart = Some(0);
        let (mut unst, mut rest, mut max_yaw, mut max_beta) = (false, false, 0.0, 0.0);
        let mut tt = 0.0;
        while tt < 15.0 {
            for e in a.step(DT, &ctl(0.9), &skyv) {
                if e.e == "unstart" {
                    unst = true;
                }
                if e.e == "restarted" {
                    rest = true;
                }
            }
            max_yaw = m::max(max_yaw, a.w.z * -1.0);
            max_beta = m::max(max_beta, -a.beta);
            tt += DT;
        }
        t.check(
            "unstart (left inlet, Mach 3): nose yaws left, then the auto restart",
            unst && rest && max_yaw > 0.005,
            format!(
                "unstart {unst}, restarted {rest}, max yaw rate left {:.2} deg/s, sideslip {:.2} deg",
                max_yaw * 57.3,
                max_beta * 57.3
            ),
            "yaw left, restart",
            "CONFIRMED",
        );
    }
    // ---- 8. landing: 175 KIAS final with ~12,000 lb of fuel, 155 KIAS touchdown, chute below 210 KIAS, brakes at the end
    {
        let mut a = mk();
        let h = 120.0;
        a.reset(
            Vector3::new(0.0, h, 0.0),
            0.0,
            tas_for(175.0, h),
            &ResetOpts { fuel: Some(12000.0 / LB), gear: 1.0, thr: 0.55, ..ResetOpts::default() },
        );
        a.gear = 1.0;
        a.gear_cmd = 1.0;
        let (mut tt, mut td, mut x0, mut stop, mut thr, mut chute_t) =
            (0.0, None::<(f64, f64, f64)>, a.pos, None, 0.55, false);
        while tt < 200.0 && a.dead.is_none() {
            let att = a.attitude().0;
            let pitch;
            if td.is_none() {
                let gamma = m::atan2(a.vel.y, m::hypot2(a.vel.x, a.vel.z));
                let want = if a.pos.y > 14.0 { -0.026 } else { -0.012 };
                let kt = if a.pos.y < 14.0 { 155.0 } else { 175.0 };
                thr = tclamp(thr + (kt - a.kias) * 0.001, 0.2, 0.66);
                pitch = tclamp((want - gamma) * 5.0 - a.w.y * 2.0 + 0.05, -1.0, 1.0);
            } else {
                thr = 0.0;
                pitch = tclamp((0.0 - att) * 1.5, -0.3, 0.3);
                if !chute_t && a.kias < 205.0 {
                    a.deploy_chute();
                    chute_t = true;
                }
            }
            let brk = if td.is_some() && a.kias < 80.0 { 1.0 } else { 0.0 };
            let evs = a.step(DT, &Ctl { pitch, brake_l: brk, brake_r: brk, ..ctl(thr) }, &landv).to_vec();
            tt += DT;
            for e in evs {
                if e.e == "touchdown" && td.is_none() {
                    td = Some((e.val3.unwrap(), e.val2.unwrap(), a.alpha * 57.3));
                    x0 = a.pos;
                }
            }
            if td.is_some() && m::hypot2(a.vel.x, a.vel.z) < 0.5 {
                stop = Some(a.pos.distance_to(x0));
                break;
            }
        }
        t.check(
            "touchdown ~155 KIAS (manual: 155 + 1 kt / 1,000 lb over 10,000)",
            td.is_some_and(|d| (d.0 - 157.0).abs() < 14.0),
            td.map_or(format!("no touchdown{}", a.dead.map_or(String::new(), |d| format!(" ({d})"))), |d| {
                format!("{} KIAS, sink {} fpm real, alpha {:.1} deg", f0(d.0), f0(d.1 * k_eq() * FT * 60.0), d.2)
            }),
            "~157",
            "CONFIRMED",
        );
        t.check(
            "rollout with the drag chute: stops",
            stop.is_some(),
            stop.map_or("did not stop".into(), |s| {
                format!("{} m world = {} ft real-equivalent", f0(s), f0(s * 4.0 * FT))
            }),
            "~ 3,000-5,000 ft",
            "INFERRED",
        );
    }
    // ---- 9. control: roll rate at 300 KEAS, pitch response
    {
        let mut a = air(25000.0, 300.0, 50000.0, None, 0.8);
        let mut tt = 0.0;
        while tt < 1.0 {
            a.step(DT, &ctl(0.6), &skyv);
            tt += DT;
        }
        let (mut pmax, mut tt) = (0.0, 0.0);
        while tt < 3.0 {
            a.step(DT, &Ctl { roll: 1.0, ..ctl(0.6) }, &skyv);
            pmax = m::max(pmax, a.w.x);
            tt += DT;
        }
        t.check(
            "full roll stick at 300 KEAS: roll rate",
            pmax * 57.3 > 25.0 && pmax * 57.3 < 90.0,
            f0(pmax * 57.3) + " deg/s",
            "25-90",
            "UNVERIFIED",
        );
        let mut b = air(25000.0, 300.0, 50000.0, None, 0.8);
        let mut tt = 0.0;
        while tt < 1.0 {
            b.step(DT, &ctl(0.6), &skyv);
            tt += DT;
        }
        let (mut nz, mut tt) = (0.0, 0.0);
        while tt < 3.0 {
            b.step(DT, &Ctl { pitch: 0.5, ..ctl(0.6) }, &skyv);
            nz = m::max(nz, b.nz);
            tt += DT;
        }
        t.check(
            "half aft stick at 300 KEAS: pulls g (3 g limit)",
            nz > 1.8 && nz < 4.5,
            format!("{nz:.2} g"),
            "1.8-4.5",
            "UNVERIFIED",
        );
    }
    println!("\n{} passed, {} failed", t.pass, t.fail.len());
    assert!(t.fail.is_empty(), "failed: {:?}", t.fail);
}
