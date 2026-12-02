//! tools/c130bench.mjs ported unchanged: the C-130H against published numbers: control signs, stability with the
//! autopilot's trim, the stall, max speed / cruise / climb, the para-drop configuration, the propellers and engines
//! (governing, NTS, feathering, three engines, Vmca, air start, beta, brakes, static thrust, reverse), take-off,
//! landing, taxi, and the cold start on GTC and cross-bleed. `cargo test -p ngc-air --test c130bench -- --nocapture`

use ngc_air::c130::{
    self as c, ApCmd, C130, Cfg, Cond, Ctl, Env, Event, FPM, FT, KT, LB, aero_coeffs, k_eq, slip_dcl, spec as P,
};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::f64::consts::PI;

const G: f64 = 9.80665;
const DT: f64 = 1.0 / 60.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}
fn lb(x: f64) -> f64 {
    x / LB
}
fn sigma_isa(ft: f64) -> f64 {
    m::pow(1.0 - 6.8756e-6 * ft, 4.2559)
}
fn world_alt(ft: f64) -> f64 {
    -6000.0 * m::log(sigma_isa(ft))
}
struct T {
    pass: usize,
    fail: Vec<String>,
}
impl T {
    fn new() -> T {
        T { pass: 0, fail: vec![] }
    }
    fn check(&mut self, name: &str, ok: bool, got: String) {
        println!("{}  {name:<64} {got}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}
fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| -1000.0, water: Some(&|_, _| false), wind: None }
}
fn land() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| false), wind: None }
}
fn ctl() -> Ctl {
    Ctl { throttle: Some([0.5; 4]), ..Ctl::default() }
}
fn thr(x: f64) -> Ctl {
    Ctl { throttle: Some([x; 4]), ..Ctl::default() }
}
fn lev(x: f64) -> Ctl {
    Ctl { lever: Some([x; 4]), throttle: Some([0.5; 4]), ..Ctl::default() }
}
fn bank(a: &C130) -> f64 {
    a.attitude().1
}
fn pitch(a: &C130) -> f64 {
    a.attitude().0
}
fn tq(a: &C130) -> f64 {
    a.eng.iter().map(|e| e.torque).fold(f64::NEG_INFINITY, m::max)
}
/// c130bench `air(kias, h, m, o)`: level flight at kias, world height h, mass m
fn air(kias: f64, h: f64, mass: f64, flap: f64, gear: f64) -> C130 {
    let mut a = C130::new(G);
    let rho = 4.9 * m::exp(-h / 6000.0);
    let tas = kias / KT * (1.225 / rho).sqrt();
    a.reset(Vector3::new(0.0, h, 0.0), 0.0, tas, 0.0, true, 60.0, flap, gear, 0.0, None);
    a.pos = Vector3::new(0.0, h, 0.0);
    a.fuel = 8000.0;
    a.payload = m::max(0.0, mass - P::EMPTY - a.fuel);
    if a.payload == 0.0 {
        a.fuel = mass - P::EMPTY;
    }
    let ks = kias / KT;
    let qs = 0.5 * 1.225 * (ks * ks) * P::S;
    let cl = mass * G / qs;
    let mut al = 0.0;
    for _ in 0..40 {
        let co = aero_coeffs(al, 0.0, &Cfg { flap: a.flap, gear: a.gear, ..Cfg::default() });
        al += (cl - co.cl) / 5.0;
    }
    a.q = ngc_core::three::Quaternion::from_axis_angle(Vector3::new(1.0, 0.0, 0.0), al);
    a
}
fn fly(
    a: &mut C130,
    secs: f64,
    mut c: impl FnMut(&mut C130, f64) -> Ctl,
    env: &Env,
    mut each: impl FnMut(&C130, f64, &[Event]),
) {
    let mut t = 0.0;
    while t < secs {
        let k = c(a, t);
        let ev = a.step(DT, &k, env).to_vec();
        each(a, t, &ev);
        if a.dead.is_some() {
            return;
        }
        t += DT;
    }
}
fn none(_: &C130, _: f64, _: &[Event]) {}
fn apc(track: f64, alt: f64, kias: f64) -> ApCmd {
    ApCmd { track, alt, kias, ..ApCmd::default() }
}

#[test]
fn signs_stability_stall() {
    let mut t = T::new();
    let ms = lb(120000.0);
    let mut a = air(130.0, 300.0, ms, 0.5, 0.0);
    fly(&mut a, 1.5, |_, _| Ctl { roll: 1.0, ..ctl() }, &sea(), none);
    t.check("yoke right rolls right", bank(&a) > 0.25, format!("bank {:.0}°", deg(bank(&a))));
    let mut a = air(130.0, 300.0, ms, 0.5, 0.0);
    fly(&mut a, 1.5, |_, _| Ctl { pitch: 0.6, ..ctl() }, &sea(), none);
    t.check(
        "yoke aft pitches up",
        pitch(&a) > 0.06 && a.nz > 1.2,
        format!("pitch {:.1}° nz {:.2}", deg(pitch(&a)), a.nz),
    );
    let mut a = air(130.0, 300.0, ms, 0.5, 0.0);
    fly(&mut a, 1.5, |_, _| Ctl { pitch: -0.6, ..ctl() }, &sea(), none);
    t.check("yoke forward pitches down", pitch(&a) < -0.04, format!("pitch {:.1}°", deg(pitch(&a))));
    let mut a = air(130.0, 300.0, ms, 0.5, 0.0);
    let h0 = a.heading();
    fly(&mut a, 3.0, |_, _| Ctl { yaw: 1.0, ..ctl() }, &sea(), none);
    t.check(
        "right pedal: nose right, left sideslip",
        h0 - a.heading() > 0.03 && a.beta < -0.02,
        format!("dHdg {:.1}° beta {:.1}°", deg(h0 - a.heading()), deg(a.beta)),
    );
    // stability
    let m130 = lb(130000.0);
    let mut a = air(180.0, 400.0, m130, 0.0, 0.0);
    fly(&mut a, 40.0, |a, _| a.autopilot(DT, &apc(0.0, 400.0, 180.0)), &sea(), none);
    let mut tc = a.autopilot(DT, &apc(0.0, 400.0, 180.0));
    tc.roll = 0.0;
    tc.yaw = 0.0;
    tc.trim_rate = 0.0;
    t.check(
        "autopilot trims level at 180 KIAS",
        a.vel.y.abs() < 0.5 && (a.kias - 180.0).abs() < 4.0 && bank(&a).abs() < 0.03,
        format!("vs {:.2} m/s {:.0} KIAS", a.vel.y, a.kias),
    );
    a.w.y += 0.08;
    fly(&mut a, 4.0, |_, _| tc, &sea(), none);
    t.check("pitch kick damps (short period) within 4 s", a.w.y.abs() < 0.01, format!("q {:.4} rad/s", a.w.y));
    a.w.x += 0.15;
    a.w.z += 0.05;
    fly(&mut a, 8.0, |_, _| tc, &sea(), none);
    t.check(
        "roll / yaw kick damps (dutch roll) within 8 s",
        a.w.x.abs() < 0.02 && a.w.z.abs() < 0.02,
        format!("p {:.3} r {:.3}", a.w.x, a.w.z),
    );
    let mut b = air(180.0, 400.0, m130, 0.0, 0.0);
    fly(&mut b, 40.0, |a, _| a.autopilot(DT, &apc(0.0, 400.0, 180.0)), &sea(), none);
    let mut tc = b.autopilot(DT, &apc(0.0, 400.0, 180.0));
    tc.roll = 0.0;
    tc.yaw = 0.0;
    tc.trim_rate = 0.0;
    let (mut ymin, mut ymax) = (1e9f64, -1e9f64);
    fly(
        &mut b,
        30.0,
        |_, _| tc,
        &sea(),
        |b, _, _| {
            ymin = m::min(ymin, b.pos.y);
            ymax = m::max(ymax, b.pos.y);
        },
    );
    t.check(
        "hands off for 30 s after trim: gentle phugoid",
        ymax - ymin < 60.0 && bank(&b).abs() < 0.35,
        format!("height band {:.1} m  bank {:.1}°", ymax - ymin, deg(bank(&b))),
    );
    // stall
    let cmax = |f: f64, dclp: f64| {
        let mut cm = 0.0f64;
        let mut al = 0.0;
        while al < 0.5 {
            cm = m::max(cm, aero_coeffs(al, 0.0, &Cfg { flap: f, dclp, ..Cfg::default() }).cl);
            al += 0.002;
        }
        cm
    };
    let vs_static = |w: f64, f: f64| (2.0 * lb(w) * G / (1.225 * P::S * cmax(f, 0.0))).sqrt() * KT;
    let vs_dyn = |w: f64, f: f64, power: f64| {
        let mut a = air(150.0, 600.0, lb(w), f, 0.0);
        let mut vmin = 999.0f64;
        fly(
            &mut a,
            70.0,
            |a, t| {
                let p = m::max(-1.0, m::min(1.0, (600.0 - a.pos.y) * 0.03 - a.vel.y * 0.12 + m::min(0.9, t / 70.0)));
                Ctl { pitch: p, ..thr(power) }
            },
            &sea(),
            |a, _, _| {
                if a.vel.y.abs() < 1.2 && a.sep < 0.5 {
                    vmin = m::min(vmin, a.kias);
                }
            },
        );
        vmin
    };
    let (s0, s100, s50) = (vs_static(155000.0, 0.0), vs_static(122000.0, 1.0), vs_static(130000.0, 0.5));
    t.check("Vs clean 155,000 lb, power off", s0 > 109.0 && s0 < 121.0, format!("{s0:.0} KIAS"));
    t.check("Vs 100 % flaps 122,000 lb, power off", s100 > 80.0 && s100 < 90.0, format!("{s100:.0} KIAS"));
    t.check("Vs 50 % flaps 130,000 lb, power off", s50 > 88.0 && s50 < 100.0, format!("{s50:.0} KIAS"));
    let d50 = vs_dyn(130000.0, 0.5, 0.0);
    t.check(
        "stall in flight 50 % flaps, idle: matches the static Vs",
        (d50 - s50).abs() < 6.0,
        format!("{d50:.0} KIAS (static {s50:.0})"),
    );
    let vs_power = |w: f64, f: f64, tt: f64| {
        let mut v = 50.0;
        for _ in 0..30 {
            let qs = 0.5 * 1.225 * v * v * P::S;
            let d = slip_dcl(tt / qs, f);
            v = (2.0 * lb(w) * G / (1.225 * P::S * cmax(f, d))).sqrt();
        }
        v * KT
    };
    let p50 = vs_power(130000.0, 0.5, 140000.0);
    t.check(
        "power-on stall below power-off (blown wing)",
        p50 < s50 * 0.95 && p50 > s50 * 0.8,
        format!("{p50:.0} KIAS (power off {s50:.0})"),
    );
    let mut a = air(120.0, 800.0, lb(120000.0), 0.5, 0.0);
    let (mut buf, mut sep_max, mut roll_max) = (0.0f64, 0.0f64, 0.0f64);
    fly(
        &mut a,
        25.0,
        |_, t| Ctl { pitch: if t < 15.0 { 1.0 } else { -0.3 }, ..thr(0.0) },
        &sea(),
        |a, _, _| {
            buf = m::max(buf, a.buffet);
            sep_max = m::max(sep_max, a.sep);
            roll_max = m::max(roll_max, bank(a).abs());
        },
    );
    let alt = a.pos.y;
    fly(&mut a, 20.0, |a, _| a.autopilot(DT, &apc(0.0, alt, 140.0)), &sea(), none);
    t.check(
        "full aft yoke: buffet, stall break, wing drop < 60°, recovery",
        buf > 0.5 && sep_max > 0.3 && roll_max < 1.05 && a.dead.is_none() && a.kias > 120.0,
        format!("buffet {buf:.2} sep {sep_max:.2} max bank {:.0}°, recovered at {:.0} KIAS", deg(roll_max), a.kias),
    );
    t.done();
}

#[test]
fn speed_climb_drop() {
    let mut t = T::new();
    let h = world_alt(20000.0);
    let mut a = air(220.0, h, lb(120000.0), 0.0, 0.0);
    fly(&mut a, 260.0, |a, _| Ctl { throttle: Some([1.0; 4]), ..a.autopilot(DT, &apc(0.0, h, 400.0)) }, &sea(), none);
    let ktas = a.tas * k_eq() * KT;
    t.check(
        "max speed 20,000 ft, max power, 120,000 lb",
        ktas > 305.0 && ktas < 335.0 && a.vel.y.abs() < 0.5,
        format!("{ktas:.0} KTAS ({:.0} KIAS)", a.kias),
    );
    let mut b = air(220.0, h, lb(120000.0), 0.0, 0.0);
    let mut lv = 0.9;
    fly(
        &mut b,
        260.0,
        |b, _| {
            let mut c = b.autopilot(DT, &apc(0.0, h, 400.0));
            lv += (1010.0 - b.eng[0].tit) * 0.00002;
            lv = m::max(0.3, m::min(1.0, lv));
            c.throttle = Some([lv; 4]);
            c
        },
        &sea(),
        none,
    );
    let kc = b.tas * k_eq() * KT;
    t.check(
        "cruise 20,000 ft at max continuous TIT 1010 °C",
        kc > 280.0 && kc < 310.0,
        format!("{kc:.0} KTAS, ff {:.0} lb/h total", b.eng[0].ff * 4.0),
    );
    let mut c = air(160.0, 150.0, lb(155000.0), 0.0, 0.0);
    let (mut lv, mut vs) = (0.8, 0.0);
    fly(
        &mut c,
        60.0,
        |c, _| {
            let mut k = c.autopilot(
                DT,
                &ApCmd { track: 0.0, alt: 3000.0, kias: 160.0, vs_max: Some(30.0), flc: true, ..ApCmd::default() },
            );
            lv += (1010.0 - c.eng[0].tit) * 0.00003;
            lv = m::max(0.3, m::min(1.0, lv));
            k.throttle = Some([lv; 4]);
            k
        },
        &sea(),
        |c, t, _| {
            if t > 40.0 {
                vs = c.vel.y;
            }
        },
    );
    let fpm = vs * k_eq() * FPM;
    t.check(
        "climb rate sea level 155,000 lb, climb power",
        fpm > 1550.0 && fpm < 2100.0,
        format!("{fpm:.0} fpm real-equivalent at {:.0} KIAS", c.kias),
    );
    // para-drop configuration
    let mut a = air(130.0, 300.0, lb(120000.0), 0.5, 0.0);
    fly(&mut a, 60.0, |a, _| a.autopilot(DT, &apc(0.0, 300.0, 130.0)), &sea(), none);
    let t0 = tq(&a);
    t.check(
        "drop run trims level at 130 KIAS (FM: 130-135 KIAS)",
        (a.kias - 130.0).abs() < 3.0 && a.vel.y.abs() < 0.4,
        format!("{:.0} KIAS, torque {t0:.0} in-lb", a.kias),
    );
    t.check(
        "drop attitude: deck near level for the jumpers",
        deg(pitch(&a)) > -2.0 && deg(pitch(&a)) < 6.0,
        format!("pitch {:.1}°", deg(pitch(&a))),
    );
    let ff: f64 = a.eng.iter().map(|e| e.ff).sum();
    t.check("drop-run fuel flow plausible", ff > 3000.0 && ff < 6500.0, format!("{ff:.0} lb/h total"));
    a.door_cmd = [1.0, 1.0];
    a.ramp_cmd = 1.0;
    fly(&mut a, 30.0, |a, _| a.autopilot(DT, &apc(0.0, 300.0, 130.0)), &sea(), none);
    t.check(
        "doors + ramp open: more torque for the same speed",
        tq(&a) > t0 + 300.0,
        format!("torque {:.0} in-lb (was {t0:.0})", tq(&a)),
    );
    let mut r = air(130.0, 300.0, lb(120000.0), 0.5, 0.0);
    fly(&mut r, 10.0, |a, _| a.autopilot(DT, &apc(0.0, 300.0, 130.0)), &sea(), none);
    let mut t30: Option<f64> = None;
    fly(
        &mut r,
        5.0,
        |r, _| {
            let mut c = r.autopilot(DT, &apc(0.0, 300.0, 130.0));
            c.roll = 1.0;
            c.yaw = 0.0;
            c
        },
        &sea(),
        |r, t, _| {
            if t30.is_none() && bank(r) > 30.0 / 57.3 {
                t30 = Some(t);
            }
        },
    );
    t.check(
        "time to 30° bank, full aileron, 130 KIAS",
        t30.is_some_and(|x| x > 1.4 && x < 3.2),
        format!("{t30:.2?} s"),
    );
    let mut q = air(130.0, 300.0, lb(120000.0), 0.5, 0.0);
    let (mut h_err, mut v_err) = (0.0f64, 0.0f64);
    fly(
        &mut q,
        120.0,
        |q, t| q.autopilot(DT, &apc(if t > 30.0 { -PI / 2.0 } else { 0.0 }, 300.0, 130.0)),
        &sea(),
        |q, t, _| {
            if t > 15.0 {
                h_err = m::max(h_err, (q.pos.y - 300.0).abs());
                v_err = m::max(v_err, (q.kias - 130.0).abs());
            }
        },
    );
    t.check(
        "autopilot: 90° turn on the run, holds ±15 m, ±8 kt",
        h_err < 15.0 && v_err < 8.0 && (q.heading() + PI / 2.0).abs() < 0.05,
        format!("max {h_err:.1} m, {v_err:.1} kt, heading {:.0}°", deg(q.heading())),
    );
    t.done();
}

#[test]
fn propellers_and_engines() {
    let mut t = T::new();
    let ap_thr =
        |x: f64, cmd: ApCmd| move |a: &mut C130, _: f64| Ctl { throttle: Some([x; 4]), ..a.autopilot(DT, &cmd) };
    let mut a = air(160.0, 300.0, lb(120000.0), 0.0, 0.0);
    fly(&mut a, 15.0, ap_thr(0.0, apc(0.0, 300.0, 160.0)), &sea(), none);
    let (mut nmin, mut nmax, mut n3) = (2.0f64, 0.0f64, 0.0f64);
    fly(&mut a, 6.0, ap_thr(1.0, apc(0.0, 300.0, 160.0)), &sea(), |a, t, _| {
        nmin = m::min(nmin, a.eng[0].n);
        nmax = m::max(nmax, a.eng[0].n);
        if t > 3.0 {
            n3 = m::max(n3, (a.eng[0].n - 1.0).abs());
        }
    });
    t.check(
        "governor: idle -> max slam, rpm stays 100 %",
        nmax < 1.04 && nmin > 0.96 && n3 < 0.02,
        format!("rpm {:.1}-{:.1} %", nmin * 100.0, nmax * 100.0),
    );
    let apf = |cmd: ApCmd| move |a: &mut C130, _: f64| a.autopilot(DT, &cmd);
    let mut b = air(140.0, 400.0, lb(120000.0), 0.5, 0.0);
    fly(&mut b, 20.0, apf(apc(0.0, 400.0, 140.0)), &sea(), none);
    b.set_cond(0, Cond::Stop);
    let (mut nts, mut tq0) = (false, 0.0);
    fly(&mut b, 4.0, apf(apc(0.0, 400.0, 140.0)), &sea(), |b, _, _| {
        if b.eng[0].nts {
            nts = true;
        }
        tq0 = b.eng[0].torque;
    });
    t.check(
        "engine cut: NTS limits the windmilling drag",
        nts && tq0 > -3500.0,
        format!("NTS {nts}, torque {tq0:.0} in-lb"),
    );
    b.set_cond(0, Cond::Feather);
    let mut tf: Option<f64> = None;
    fly(&mut b, 12.0, apf(apc(0.0, 400.0, 140.0)), &sea(), |b, t, _| {
        if tf.is_none() && b.eng[0].beta > 92.0 {
            tf = Some(t);
        }
    });
    t.check(
        "feathered: 92.5° in ~4-6 s, prop stops",
        tf.is_some_and(|x| x < 7.0) && b.eng[0].n < 0.05,
        format!("feathered in {tf:.1?} s, rpm {:.1} %", b.eng[0].n * 100.0),
    );
    fly(&mut b, 40.0, apf(apc(0.0, 400.0, 140.0)), &sea(), none);
    t.check(
        "three engines: holds 140 KIAS level with rudder trim",
        (b.pos.y - 400.0).abs() < 15.0 && (b.kias - 140.0).abs() < 6.0 && b.heading().abs() < 0.05,
        format!("alt {:.0} {:.0} KIAS rudder {:.1}°", b.pos.y, b.kias, deg(b.surf.rud)),
    );
    let mut vmca: Option<f64> = None;
    let mut k = 140.0;
    while k >= 80.0 {
        let mut cc = air(k, 400.0, lb(120000.0), 0.5, 0.0);
        cc.set_cond(0, Cond::Feather);
        cc.eng[0].beta = 92.5;
        cc.eng[0].n = 0.0;
        cc.eng[0].run = false;
        let mut lost = false;
        fly(
            &mut cc,
            25.0,
            ap_thr(
                1.0,
                ApCmd { track: 0.0, alt: 400.0, kias: k, vs_max: Some(30.0), bank_max: Some(0.09), flc: false },
            ),
            &sea(),
            |cc, t, _| {
                if t > 8.0 && cc.heading().abs() > 0.35 {
                    lost = true;
                }
            },
        );
        if lost {
            vmca = Some(k + 4.0);
            break;
        }
        k -= 4.0;
    }
    t.check(
        "Vmca (outboard feathered, others max, ≤5° bank)",
        vmca.is_some_and(|v| v > 85.0 && v < 112.0),
        format!("{vmca:?} KIAS"),
    );
    let mut d = air(160.0, 400.0, lb(120000.0), 0.0, 0.0);
    d.set_cond(0, Cond::Feather);
    d.eng[0].beta = 92.5;
    d.eng[0].n = 0.0;
    d.eng[0].run = false;
    fly(&mut d, 5.0, apf(apc(0.0, 400.0, 160.0)), &sea(), none);
    d.set_cond(0, Cond::Airstart);
    let mut tl: Option<f64> = None;
    fly(&mut d, 30.0, apf(apc(0.0, 400.0, 160.0)), &sea(), |_, t, ev| {
        if tl.is_none() && ev.iter().any(|e| e.e == "lightoff") {
            tl = Some(t);
        }
    });
    d.set_cond(0, Cond::Run);
    fly(&mut d, 10.0, apf(apc(0.0, 400.0, 160.0)), &sea(), none);
    t.check(
        "air start: unfeather, light-off, on speed",
        tl.is_some_and(|x| x < 15.0) && d.eng[0].run && (d.eng[0].n - 1.0).abs() < 0.02,
        format!("light-off at {tl:.1?} s, rpm {:.1} %", d.eng[0].n * 100.0),
    );
    // ground
    let mut e = C130::new(G);
    e.reset_ground(0.0, 0.0, 0.0, 0.0, true);
    e.fuel = 8000.0;
    e.payload = lb(120000.0) - P::EMPTY - e.fuel;
    let landv = land();
    fly(&mut e, 4.0, |_, _| Ctl { brake_l: 1.0, brake_r: 1.0, ..lev(18.0) }, &landv, none);
    let (gn, gt) = (e.eng[0].n, e.total_thrust());
    t.check(
        "ground idle (beta): ~100 % rpm, small thrust (it creeps)",
        (gn - 1.0).abs() < 0.03 && gt.abs() < 4.0 * 9000.0,
        format!("rpm {:.1} % thrust {:.1} kN", gn * 100.0, gt / 1000.0),
    );
    let mut lv = 0.5;
    fly(
        &mut e,
        8.0,
        |e, _| {
            lv += (10000.0 - tq(e)) * 2e-6;
            lv = m::max(0.0, m::min(1.0, lv));
            Ctl { brake_l: 1.0, brake_r: 1.0, ..thr(lv) }
        },
        &landv,
        none,
    );
    t.check(
        "brakes hold 10,000 in-lb on all four",
        m::hypot2(e.vel.x, e.vel.z) < 0.3,
        format!("creep {:.2} m/s", m::hypot2(e.vel.x, e.vel.z)),
    );
    e.pos = Vector3::new(0.0, e.pos.y, 0.0);
    e.vel = Vector3::ZERO;
    fly(
        &mut e,
        8.0,
        |e, _| {
            lv += (19600.0 - tq(e)) * 2e-6;
            lv = m::max(0.0, m::min(1.0, lv));
            e.pos.z = 0.0;
            e.vel.z = 0.0;
            Ctl { brake_l: 1.0, brake_r: 1.0, ..thr(lv) }
        },
        &landv,
        none,
    );
    let ts = e.total_thrust() / 4.0;
    t.check("static thrust per engine at 19,600 in-lb", ts > 52000.0 && ts < 70000.0, format!("{:.1} kN", ts / 1000.0));
    fly(&mut e, 3.0, |_, _| Ctl { brake_l: 1.0, brake_r: 1.0, ..lev(0.0) }, &landv, none);
    t.check(
        "max reverse: negative thrust",
        e.total_thrust() < -40000.0,
        format!("{:.0} kN beta {:.1}°", e.total_thrust() / 1000.0, e.eng[0].beta),
    );
    t.done();
}

#[test]
fn ground_ops_and_start() {
    let mut t = T::new();
    let landv = land();
    let mut a = C130::new(G);
    a.reset_ground(0.0, 0.0, 0.0, 0.0, true);
    a.fuel = 12000.0;
    a.payload = lb(155000.0) - P::EMPTY - a.fuel;
    a.flap_sel = 0.5;
    a.flap = 0.5;
    let (mut lv, mut x50, mut xlo, mut vlo) = (0.5, None::<f64>, None::<f64>, 0.0);
    fly(
        &mut a,
        60.0,
        |a, _| {
            lv += (19600.0 - tq(a)) * 3e-6;
            lv = m::max(0.0, m::min(1.0, lv));
            let rot = a.kias > 115.0;
            Ctl {
                pitch: if rot { m::max(-0.5, m::min(1.0, (0.13 - pitch(a)) * 9.0 - a.w.y * 1.5)) } else { -0.05 },
                ..thr(lv)
            }
        },
        &landv,
        |a, _, _| {
            let d = -a.pos.z;
            if xlo.is_none() && !a.on_ground && a.pos.y > 3.2 {
                xlo = Some(d);
                vlo = a.kias;
            }
            if x50.is_none() && a.pos.y - 2.62 > 15.24 {
                x50 = Some(d);
            }
        },
    );
    t.check(
        "take-off run, 155,000 lb, flaps 50 %",
        xlo.is_some_and(|x| x * 4.0 * FT > 3050.0 && x * 4.0 * FT < 4100.0),
        format!("{:.0} ft, lift-off {vlo:.0} KIAS", xlo.unwrap_or(0.0) * 4.0 * FT),
    );
    let d50 = match (x50, xlo) {
        (Some(a5), Some(lo)) => (lo * 4.0 + (a5 - lo)) * FT,
        _ => 0.0,
    };
    t.check("take-off to 50 ft", d50 > 3800.0 && d50 < 6200.0, format!("{d50:.0} ft"));
    let mut l = air(110.0, 30.0, lb(122000.0), 1.0, 1.0);
    l.pos.y = 12.0;
    let mut td: Option<(f64, f64, f64)> = None;
    let tdz = std::cell::Cell::new(false);
    fly(
        &mut l,
        70.0,
        |l, _| {
            if tdz.get() {
                let slow = m::hypot2(l.vel.x, l.vel.z) < 4.0;
                return Ctl { pitch: -0.2, brake_l: 1.0, brake_r: 1.0, ..lev(if slow { 18.0 } else { 0.0 }) };
            }
            let mut c =
                l.autopilot(DT, &ApCmd { track: 0.0, alt: 2.62, kias: 105.0, vs_max: Some(1.0), ..ApCmd::default() });
            c.throttle = c.throttle.map(|t| t.map(|v| m::min(v, 0.5)));
            c
        },
        &landv,
        |l, _, ev| {
            for e in ev {
                if e.e == "touchdown" && td.is_none() {
                    td = Some((l.pos.z, l.kias, e.val2.unwrap()));
                    tdz.set(true);
                }
            }
        },
    );
    let roll = td.map_or(0.0, |x| (x.0 - l.pos.z) * 4.0 * FT);
    t.check(
        "landing: touchdown and stop with reverse + brakes",
        td.is_some() && l.dead.is_none() && m::hypot2(l.vel.x, l.vel.z) < 0.5 && roll > 700.0 && roll < 2600.0,
        format!("touchdown {:?}, ground roll {roll:.0} ft", td.map(|x| (x.1, x.2 * k_eq() * FPM))),
    );
    let mut tx = C130::new(G);
    tx.reset_ground(0.0, 0.0, 0.0, 0.0, true);
    tx.fuel = 8000.0;
    fly(&mut tx, 2.0, |_, _| lev(18.0), &landv, none);
    let (mut turned, mut hp) = (0.0, tx.heading());
    fly(
        &mut tx,
        20.0,
        |tx, _| Ctl { tiller: Some(0.5), ..lev(if m::hypot2(tx.vel.x, tx.vel.z) < 3.0 { 30.0 } else { 18.0 }) },
        &landv,
        |tx, _, _| {
            let mut d = tx.heading() - hp;
            d = (d + 3.0 * PI) % (2.0 * PI) - PI;
            turned += d;
            hp = tx.heading();
        },
    );
    t.check(
        "taxi: tiller right turns right",
        turned < -0.5 && tx.on_ground,
        format!("turned {:.0}° right", deg(-turned)),
    );
    fly(&mut tx, 10.0, |_, _| Ctl { brake_l: 1.0, brake_r: 1.0, ..lev(18.0) }, &landv, none);
    let p1 = tx.pos;
    fly(&mut tx, 6.0, |_, _| Ctl { brake_l: 1.0, brake_r: 1.0, ..lev(18.0) }, &landv, none);
    t.check(
        "brakes: stops, then no creep (< 1 cm/s)",
        tx.pos.distance_to(p1) < 0.06,
        format!("creep {:.3} m", tx.pos.distance_to(p1)),
    );
    // cold start
    let mut a = C130::new(G);
    a.reset_ground(0.0, 0.0, 0.0, 0.0, false);
    a.fuel = 8000.0;
    a.payload = 2000.0;
    let c0 = Ctl { brake_l: 1.0, brake_r: 1.0, ..lev(18.0) };
    t.check(
        "no battery: the start button does nothing",
        !a.start_engine(2) && !a.eng[2].starter,
        format!("starter {}", a.eng[2].starter),
    );
    a.battery = true;
    t.check("no bleed air (GTC off): no start", !a.start_engine(2), format!("bleed {}", a.bleed()));
    a.gtc.cmd = true;
    let mut tg: Option<f64> = None;
    fly(
        &mut a,
        40.0,
        |_, _| c0,
        &landv,
        |a, t, _| {
            if tg.is_none() && a.bleed() > 0.0 {
                tg = Some(t);
            }
        },
    );
    t.check(
        "GTC on-speed, bleed air on the manifold",
        tg.is_some_and(|x| x > 10.0 && x < 35.0),
        format!("bleed after {tg:.1?} s"),
    );
    a.set_cond(2, Cond::Run);
    a.start_engine(2);
    let (mut lo, mut so, mut on) = (None::<(f64, f64)>, None::<(f64, f64)>, None::<(f64, f64)>);
    fly(
        &mut a,
        70.0,
        |_, _| c0,
        &landv,
        |_, t, evs| {
            for e in evs {
                if e.k != Some(2) {
                    continue;
                }
                match e.e {
                    "lightoff" if lo.is_none() => lo = Some((t, e.val.unwrap())),
                    "starterout" if so.is_none() => so = Some((t, e.val.unwrap())),
                    "onspeed" if on.is_none() => on = Some((t, e.val2.unwrap())),
                    _ => {}
                }
            }
        },
    );
    t.check("#3 light-off at 16 % (fuel and ignition)", lo.is_some_and(|x| x.1 > 0.15 && x.1 < 0.2), format!("{lo:?}"));
    t.check("#3 TIT peak in the normal start band", on.is_some_and(|x| x.1 > 740.0 && x.1 < 830.0), format!("{on:?}"));
    t.check("#3 starter drops out at 60 %", so.is_some_and(|x| x.1 >= 0.59 && x.1 < 0.63), format!("{so:?}"));
    t.check(
        "#3 to ground idle in under a minute",
        on.is_some_and(|x| x.0 < 60.0) && (a.eng[2].n - 1.0).abs() < 0.03,
        format!("now {:.1} %", a.eng[2].n * 100.0),
    );
    a.gtc.cmd = false;
    fly(&mut a, 15.0, |_, _| c0, &landv, none);
    for k in [3, 1, 0] {
        a.set_cond(k, Cond::Run);
        a.start_engine(k);
        fly(&mut a, 45.0, |_, _| c0, &landv, none);
    }
    t.check(
        "3-4-2-1 all running on cross-bleed, rpm 94-102 %",
        a.eng.iter().all(|e| e.run && e.n > 0.94 && e.n < 1.02),
        format!("{:?}", a.eng.map(|e| (e.n * 100.0).round())),
    );
    let _ = c::INLB;
    t.done();
}
