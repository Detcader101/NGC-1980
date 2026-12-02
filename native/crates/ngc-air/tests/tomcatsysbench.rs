//! tools/tomcatsysbench.mjs ported unchanged: the player's F-14A systems (tomcatsys.js, tomcatdamage.js) on the real
//! Tomcat sim: the wing sweep controls, the AFCS, the TF30 start air and airstarts, the start on the switches and the
//! generators, the compressor stall procedure, the damage model. Its last check (the HORNET's jetfingerprint) is
//! tests/jetfingerprint.rs. `cargo test -p ngc-air --test tomcatsysbench -- --nocapture`

use ngc_air::airframe::{Airframe, Ctl, Env, Event, KT, Mods, Stores};
use ngc_air::fd::{Fd, FdOpts};
use ngc_air::tomcat::{cadc_sweep, create_tomcat_sim, loadout};
use ngc_air::tomcatdamage::{TPARTS, TomcatDamage};
use ngc_air::tomcatsys::*;
use ngc_core::jsmath as m;
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Quaternion, Vector3};
use std::f64::consts::PI;

const G: f64 = 9.0;
const DT: f64 = 1.0 / 60.0;
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}
struct Bench {
    pass: usize,
    fail: Vec<String>,
}
impl Bench {
    fn new() -> Self {
        Bench { pass: 0, fail: vec![] }
    }
    fn check(&mut self, name: &str, ok: bool, got: String) {
        println!("{}  {:<58} {}", if ok { "PASS" } else { "FAIL" }, name, got);
        if ok { self.pass += 1 } else { self.fail.push(name.to_string()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}
fn sea() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| true), surf_vel: None, carrier: None, mods: None }
}
fn land() -> Env<'static> {
    Env { ground_y: &|_, _| 0.0, water: Some(&|_, _| false), surf_vel: None, carrier: None, mods: None }
}
fn ctl3(pitch: f64, roll: f64, thr: f64) -> Ctl {
    Ctl { pitch, roll, yaw: 0.0, throttle: vec![thr, thr], brake_l: 0.0, brake_r: 0.0 }
}
fn ctl0() -> Ctl {
    ctl3(0.0, 0.0, 0.6)
}
fn brakes() -> Ctl {
    Ctl { brake_l: 1.0, brake_r: 1.0, ..ctl3(0.0, 0.0, 0.0) }
}
fn air(eas: f64, alt: f64, seed: Option<u32>) -> Airframe {
    let mut a = create_tomcat_sim(G, None, Some(seed.unwrap_or(5)));
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, alt);
    let rho = 4.9 * m::exp(-a.pos.y / 6000.0);
    let tas = eas * (1.225 / rho).sqrt();
    a.vel = Vector3::new(0.0, 0.0, -tas);
    for e in &mut a.eng {
        e.n = 0.9;
    }
    a.fuel = 4500.0;
    a.stores = Stores::List(loadout("cap"));
    a.tc.as_mut().unwrap().sweep = cadc_sweep(tas / 170.0);
    a
}
fn sw(a: &Airframe) -> f64 {
    a.tc.as_ref().unwrap().sweep
}
/// tomcatsysbench `holder(A, alt, eas, bank)`: a pilot on the flight director
struct Holder {
    fd: Fd,
    alt: f64,
    eas: f64,
    bank: f64,
}
fn holder(a: &Airframe, alt: f64, eas: f64, bank: f64) -> Holder {
    Holder { fd: Fd::new(a, FdOpts { gmax: Some(6.0), ..FdOpts::default() }), alt, eas, bank }
}
impl Holder {
    fn ctl(&mut self, a: &mut Airframe) -> Ctl {
        let att = a.attitude();
        let n =
            m::cos(att.0) / m::max(0.3, m::cos(att.1)) + clamp((self.alt - a.pos.y) * 0.02 - a.vel.y * 0.1, -0.6, 0.8);
        let pitch = self.fd.pitch_for(a, n, DT);
        let roll = self.fd.roll_for(a, self.bank);
        let thr = self.fd.throttle_for(a, self.eas, DT, true);
        ctl3(pitch, roll, thr)
    }
}
fn fly(
    a: &mut Airframe,
    secs: f64,
    mut c: impl FnMut(&mut Airframe, f64) -> Ctl,
    env: &Env,
    mut each: impl FnMut(&Airframe, f64, &[Event]),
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
fn none(_: &Airframe, _: f64, _: &[Event]) {}

#[test]
fn wing_sweep_controls() {
    let mut b = Bench::new();
    let (sea, landenv) = (sea(), land());
    let mut a = air(250.0, 300.0, None);
    let mut s = SweepControl::default();
    let mut h = holder(&a, 300.0, 0.0, 0.0);
    fly(
        &mut a,
        25.0,
        |a, _| {
            sweep_step(&mut s, a, false, false, DT, true);
            let mut c = h.ctl(a);
            c.throttle = vec![1.0, 1.0];
            c
        },
        &sea,
        none,
    );
    b.check(
        "AUTO: the wings follow the CADC program",
        (sw(&a) - cadc_sweep(a.mach)).abs() < 3.0 && sw(&a) > 55.0,
        format!("M {:.2}  sweep {:.1}°  program {:.1}°", a.mach, sw(&a), cadc_sweep(a.mach)),
    );
    let mut bb = air(150.0, 300.0, None);
    let mut sb = SweepControl::default();
    let mut hb = holder(&bb, 300.0, 150.0, 0.0);
    fly(
        &mut bb,
        5.0,
        |a, _| {
            sweep_step(&mut sb, a, false, true, DT, true);
            hb.ctl(a)
        },
        &sea,
        none,
    );
    fly(
        &mut bb,
        4.0,
        |a, _| {
            sweep_step(&mut sb, a, false, false, DT, true);
            hb.ctl(a)
        },
        &sea,
        none,
    );
    b.check(
        "MAN aft (thumb switch held 5 s): wings sweep aft of the program",
        sb.mode == SwMode::Man && sw(&bb) > 60.0 && bb.mach < 0.6,
        format!("mode {}  sweep {:.0}° at M {:.2}", sb.mode.as_str(), sw(&bb), bb.mach),
    );
    let mut c = air(250.0, 300.0, None);
    let mut sc = SweepControl::default();
    let mut hc = holder(&c, 300.0, 250.0, 0.0);
    sweep_press(&mut sc, &c, "fwd");
    for _ in 0..12 {
        sweep_press(&mut sc, &c, "fwd");
    }
    fly(
        &mut c,
        8.0,
        |a, _| {
            sweep_step(&mut sc, a, false, false, DT, true);
            hc.ctl(a)
        },
        &sea,
        none,
    );
    b.check(
        "MAN forward of the program: the CADC still wins",
        sw(&c) >= cadc_sweep(c.mach) - 2.0,
        format!("cmd {}°  sweep {:.0}° at M {:.2}", sc.cmd, sw(&c), c.mach),
    );
    sweep_press(&mut sb, &bb, "auto");
    fly(
        &mut bb,
        5.0,
        |a, _| {
            sweep_step(&mut sb, a, false, false, DT, true);
            hb.ctl(a)
        },
        &sea,
        none,
    );
    b.check(
        "AUTO again: back to the program",
        sb.mode == SwMode::Auto && (sw(&bb) - cadc_sweep(bb.mach)).abs() < 2.0,
        format!("sweep {:.0}° program {:.0}°", sw(&bb), cadc_sweep(bb.mach)),
    );
    let mut e = air(250.0, 300.0, None);
    let mut se = SweepControl::default();
    let mut he = holder(&e, 300.0, 250.0, 0.0);
    fly(
        &mut e,
        4.0,
        |a, _| {
            sweep_step(&mut se, a, false, false, DT, true);
            he.ctl(a)
        },
        &sea,
        none,
    );
    sweep_press(&mut se, &e, "emer");
    fly(
        &mut e,
        4.0,
        |a, _| {
            sweep_step(&mut se, a, true, false, DT, true);
            he.ctl(a)
        },
        &sea,
        none,
    );
    fly(
        &mut e,
        3.0,
        |a, _| {
            sweep_step(&mut se, a, false, false, DT, true);
            he.ctl(a)
        },
        &sea,
        none,
    );
    b.check(
        "EMER handle: wings forward of the program at speed",
        se.mode == SwMode::Emer && sw(&e) < cadc_sweep(e.mach) - 15.0,
        format!("handle {:.0}°  sweep {:.0}° at M {:.2}", se.handle, sw(&e), e.mach),
    );
    fly(
        &mut e,
        7.0,
        |a, _| {
            sweep_step(&mut se, a, false, true, DT, true);
            he.ctl(a)
        },
        &sea,
        none,
    );
    b.check(
        "EMER in the air: the handle stops at 68° (no OVER)",
        se.handle <= 68.0 && se.mode == SwMode::Emer && sw(&e) <= 68.5,
        format!("handle {:.0}°  sweep {:.1}°", se.handle, sw(&e)),
    );
    let mut o = create_tomcat_sim(G, None, None);
    o.reset(0.0, 0.0, 0.0, 0.0, true, false, 0.0, 0.0);
    let mut so = SweepControl::default();
    sweep_press(&mut so, &o, "emer");
    fly(
        &mut o,
        12.0,
        |a, _| {
            sweep_step(&mut so, a, false, true, DT, true);
            brakes()
        },
        &landenv,
        none,
    );
    b.check(
        "OVERSWEEP on deck: 75°",
        so.mode == SwMode::Over && sw(&o) > 74.0,
        format!("mode {}  handle {:.0}  sweep {:.1}°", so.mode.as_str(), so.handle, sw(&o)),
    );
    sweep_press(&mut so, &o, "emer");
    fly(
        &mut o,
        8.0,
        |a, _| {
            sweep_step(&mut so, a, false, false, DT, true);
            brakes()
        },
        &landenv,
        none,
    );
    b.check(
        "handle stowed on deck (flaps down): wings come forward to 20°",
        so.mode == SwMode::Auto && sw(&o) < 21.0,
        format!("sweep {:.1}°", sw(&o)),
    );
    let mut f = air(170.0, 300.0, None);
    let mut sf = SweepControl::default();
    let mut hf = holder(&f, 300.0, 0.0, 0.0);
    fly(
        &mut f,
        3.0,
        |a, _| {
            sweep_step(&mut sf, a, false, false, DT, true);
            hf.ctl(a)
        },
        &sea,
        none,
    );
    let s0 = sw(&f);
    fly(
        &mut f,
        20.0,
        |a, _| {
            sweep_step(&mut sf, a, false, false, DT, false);
            let mut c = hf.ctl(a);
            c.throttle = vec![1.0, 1.0];
            c
        },
        &sea,
        none,
    );
    b.check(
        "CADC failed: the wings stay put while Mach rises",
        (sw(&f) - s0).abs() < 1.0 && f.mach > 0.85 && sf.frozen.is_some(),
        format!("sweep {s0:.0}° -> {:.0}° at M {:.2}", sw(&f), f.mach),
    );
    sweep_press(&mut sf, &f, "emer");
    fly(
        &mut f,
        5.0,
        |a, _| {
            sweep_step(&mut sf, a, false, true, DT, false);
            let mut c = hf.ctl(a);
            c.throttle = vec![1.0, 1.0];
            c
        },
        &sea,
        none,
    );
    b.check(
        "CADC failed: the EMER handle sweeps them",
        sw(&f) > s0 + 20.0,
        format!("sweep {:.0}° (handle {:.0}°)", sw(&f), sf.handle),
    );
    let mut l = air(120.0, 300.0, None);
    let mut sl = SweepControl::default();
    let mut hl = holder(&l, 300.0, 120.0, 0.0);
    l.tc.as_mut().unwrap().sweep = 40.0;
    l.flap_sel = 2;
    fly(
        &mut l,
        4.0,
        |a, _| {
            sweep_step(&mut sl, a, false, false, DT, true);
            hl.ctl(a)
        },
        &sea,
        none,
    );
    b.check("flaps down: wings run forward to 20°", sw(&l) < 20.5, format!("sweep {:.1}°", sw(&l)));
    let rate = |hyd: f64| {
        let mut r = create_tomcat_sim(G, None, None);
        r.reset(0.0, 0.0, 0.0, 0.0, true, false, 0.0, 0.0);
        let mut sr = SweepControl::default();
        sweep_press(&mut sr, &r, "emer");
        sr.handle = 68.0;
        let mut t68 = 0.0;
        let env = Env {
            mods: Some(Mods { eng: vec![1.0, 1.0], hyd, fcs_ok: true, gear_ok: true, hook_ok: true, fire: None }),
            ..land()
        };
        fly(
            &mut r,
            10.0,
            |a, _| {
                sweep_step(&mut sr, a, false, false, DT, true);
                brakes()
            },
            &env,
            |a, t, _| {
                if t68 == 0.0 && sw(a) > 67.5 {
                    t68 = t;
                }
            },
        );
        t68
    };
    let (t2, t1) = (rate(1.0), rate(0.2));
    b.check(
        "20->68° in ~3.2 s on both hydraulics, ~6.4 s on one",
        t2 > 2.8 && t2 < 3.8 && t1 > 5.8 && t1 < 7.2,
        format!("{t2:.1} s / {t1:.1} s"),
    );
    b.done();
}

#[test]
fn afcs() {
    let mut b = Bench::new();
    let sea = sea();
    let mut a = air(160.0, 600.0, None);
    let mut fd = Fd::new(&a, FdOpts::default());
    let mut ap = Afcs::default();
    let mut h = holder(&a, 600.0, 160.0, 0.0);
    fly(&mut a, 8.0, |a, _| h.ctl(a), &sea, none);
    let why = afcs_engage(&mut ap, &a, ApMode::Att, true);
    let (p0, h0) = (a.attitude().0, a.heading());
    let (mut pmax, mut hmax) = (0.0f64, 0.0f64);
    let mut fd_t = Fd::new(&a, FdOpts::default());
    fly(
        &mut a,
        30.0,
        |a, _| {
            let mut c = ctl3(0.0, 0.0, fd_t.throttle_for(a, 160.0, DT, true));
            afcs_step(&mut ap, a, &mut fd, &mut c, DT, true);
            c
        },
        &sea,
        |a, _, _| {
            pmax = m::max(pmax, (a.attitude().0 - p0).abs());
            hmax = m::max(hmax, (a.heading() - h0).abs());
        },
    );
    b.check(
        "ATT hold, hands off for 30 s: pitch and heading held",
        why.is_empty() && ap.mode == ApMode::Att && deg(pmax) < 1.5 && deg(hmax) < 2.0,
        format!("pitch drift {:.2}°  heading {:.2}°", deg(pmax), deg(hmax)),
    );
    fly(
        &mut a,
        1.0,
        |a, _| {
            let mut c = ctl3(0.12, 0.0, fd_t.throttle_for(a, 160.0, DT, true));
            afcs_step(&mut ap, a, &mut fd, &mut c, DT, true);
            c
        },
        &sea,
        none,
    );
    fly(
        &mut a,
        0.4,
        |a, _| {
            let mut c = ctl3(0.0, 0.0, 1.0);
            afcs_step(&mut ap, a, &mut fd, &mut c, DT, true);
            c
        },
        &sea,
        none,
    );
    let p1 = a.attitude().0;
    let mut d1 = 0.0f64;
    let refp = std::cell::Cell::new(0.0);
    fly(
        &mut a,
        10.0,
        |a, _| {
            let mut c = ctl3(0.0, 0.0, 1.0);
            afcs_step(&mut ap, a, &mut fd, &mut c, DT, true);
            refp.set(ap.r#ref.pitch);
            c
        },
        &sea,
        |a, _, _| d1 = m::max(d1, (a.attitude().0 - refp.get()).abs()),
    );
    b.check(
        "stick steering: the new attitude is held after you let go",
        deg(ap.r#ref.pitch) > 4.0 && deg(d1) < 1.5,
        format!(
            "new pitch {:.1}° (at release {:.1}°), error max {:.2}° in 10 s at {:.0} KEAS",
            deg(ap.r#ref.pitch),
            deg(p1),
            deg(d1),
            a.eas * KT
        ),
    );
    let mut bb = air(170.0, 500.0, None);
    let mut fb = Fd::new(&bb, FdOpts::default());
    let mut apb = Afcs::default();
    let mut hb = holder(&bb, 500.0, 170.0, 0.0);
    fly(&mut bb, 6.0, |a, _| hb.ctl(a), &sea, none);
    afcs_engage(&mut apb, &bb, ApMode::Alt, true);
    let mut fdb = Fd::new(&bb, FdOpts::default());
    let fdr = Fd::new(&bb, FdOpts::default());
    fly(
        &mut bb,
        3.0,
        |a, _| {
            let mut c = ctl3(0.0, fdr.roll_for(a, 0.55), fdb.throttle_for(a, 170.0, DT, true));
            afcs_step(&mut apb, a, &mut fb, &mut c, DT, true);
            c
        },
        &sea,
        none,
    );
    let (mut amax, mut roll_avg, mut n) = (0.0f64, 0.0, 0.0);
    let ref_alt = std::cell::Cell::new(0.0);
    fly(
        &mut bb,
        30.0,
        |a, _| {
            let mut c = ctl3(0.0, 0.0, fdb.throttle_for(a, 170.0, DT, true));
            afcs_step(&mut apb, a, &mut fb, &mut c, DT, true);
            ref_alt.set(apb.r#ref.alt);
            c
        },
        &sea,
        |a, _, _| {
            amax = m::max(amax, (a.pos.y - ref_alt.get()).abs());
            roll_avg += a.attitude().1;
            n += 1.0;
        },
    );
    b.check(
        "ALT hold through a 30° banked turn, 30 s",
        amax < 15.0 && deg(roll_avg / n) > 22.0,
        format!("altitude error max {amax:.1} m, bank {:.0}°", deg(roll_avg / n)),
    );
    let mut c = air(160.0, 600.0, None);
    let mut fc = Fd::new(&c, FdOpts::default());
    let mut apc = Afcs::default();
    afcs_engage(&mut apc, &c, ApMode::Att, true);
    c.gear_cmd = 1.0;
    let r = afcs_step(&mut apc, &mut c, &mut fc, &mut ctl0(), DT, true);
    b.check(
        "gear handle down: the autopilot drops out",
        r == "drop" && apc.mode == ApMode::Off && apc.drop > 0.0,
        format!("{r}  mode {:?}", apc.mode),
    );
    let d2 = air(160.0, 600.0, None);
    let mut apd = Afcs::default();
    let why = afcs_engage(&mut apd, &d2, ApMode::Att, false);
    b.check(
        "stab aug off: the autopilot will not engage",
        !why.is_empty() && apd.mode == ApMode::Off,
        format!("\"{why}\""),
    );
    let mut e = air(160.0, 600.0, None);
    e.q = Quaternion::from_axis_angle(Vector3::new(0.0, 0.0, 1.0), -1.4);
    b.check(
        "past 57° of bank: will not engage (\"level the wings\")",
        !afcs_engage(&mut Afcs::default(), &e, ApMode::Att, true).is_empty(),
        "refused".into(),
    );
    b.done();
}

#[test]
fn start_air_and_airstarts() {
    let mut b = Bench::new();
    let sea = sea();
    let mut a = create_tomcat_sim(G, None, None);
    a.reset(0.0, 0.0, 0.0, 0.0, false, false, 0.0, 0.0);
    b.check(
        "on deck: the air start cart",
        start_air(&a, &[0, 1]) == Some(StartAir::Cart),
        format!("{:?}", start_air(&a, &[0, 1])),
    );
    let mut bb = air(150.0, 600.0, None);
    bb.eng[0].run = false;
    bb.eng[0].n = 0.1;
    b.check(
        "one engine out in the air: cross-bleed from the other",
        start_air(&bb, &[0]) == Some(StartAir::Xbleed),
        format!("{:?}", start_air(&bb, &[0])),
    );
    let mut c = air(100.0, 600.0, None);
    for e in &mut c.eng {
        e.run = false;
        e.n = 0.1;
    }
    b.check("both out, slow: no start air", start_air(&c, &[0, 1]).is_none(), format!("{:?}", start_air(&c, &[0, 1])));
    let mut d = air(140.0, 1500.0, None);
    for e in &mut d.eng {
        e.run = false;
        e.n = 0.1;
    }
    fly(&mut d, 0.1, |_, _| ctl3(0.0, 0.0, 0.0), &sea, none);
    b.check(
        "both out, 270 KEAS: windmill airstart possible",
        start_air(&d, &[0, 1]) == Some(StartAir::Windmill),
        format!("{:?}", start_air(&d, &[0, 1])),
    );
    for e in &mut d.eng {
        e.start = 0.01;
    }
    let mut lit = None;
    let mut hd = holder(&d, 1500.0, 140.0, 0.0);
    fly(
        &mut d,
        20.0,
        |a, _| {
            let mut c = hd.ctl(a);
            c.throttle = vec![0.0, 0.0];
            c
        },
        &sea,
        |_, t, ev| {
            if lit.is_none() && ev.iter().any(|e| e.e == "lightoff") {
                lit = Some(t);
            }
        },
    );
    b.check(
        "windmill airstart: light-off and back to idle",
        lit.is_some() && d.eng.iter().all(|e| e.run && e.n > 0.6),
        format!("light-off at {lit:.1?} s, rpm {:.0}/{:.0}", d.eng[0].n * 100.0, d.eng[1].n * 100.0),
    );
    b.done();
}

/// a cold jet on the deck
fn deck() -> Airframe {
    let mut a = create_tomcat_sim(G, None, Some(2));
    a.reset(0.0, 0.0, 0.0, 0.0, false, false, 0.0, 0.0);
    a.fuel = 4000.0;
    for e in &mut a.eng {
        e.n = 0.0;
        e.run = false;
    }
    a
}
/// tomcatsysbench `run(A, SS, secs, each)`
fn run(
    a: &mut Airframe,
    ss: &mut Start,
    secs: f64,
    mut each: impl FnMut(&mut Airframe, &mut Start, f64, &[(&'static str, usize)], &[Event]),
) {
    let land = land();
    let mut t = 0.0;
    while t < secs {
        let ev = start_step(ss, a, DT, true, None);
        let e2 = a.step(DT, &ctl3(0.0, 0.0, 0.0), &land).to_vec();
        start_post(ss, a);
        each(a, ss, t, &ev, &e2);
        t += DT;
    }
}

#[test]
fn start_on_the_switches() {
    let mut b = Bench::new();
    let sea = sea();
    let mut a = deck();
    let mut ss = Start::new(false);
    let (mut lit, mut out, mut gen_t, mut motor20, mut max_off) = (None, None, None, None, 0.0f64);
    let mut thr_moved = false;
    start_press(&mut ss, &a, "crankR");
    run(&mut a, &mut ss, 60.0, |a, ss, t, ev, e2| {
        if ss.thr_off[1] {
            max_off = m::max(max_off, a.eng[1].n);
        }
        if !thr_moved && a.eng[1].n >= 0.2 {
            thr_moved = true;
            motor20 = Some(t);
            start_press(ss, a, "thrR");
        }
        if lit.is_none() && e2.iter().any(|e| e.e == "lightoff") {
            lit = Some(t);
        }
        if out.is_none() && ev.iter().any(|e| e.0 == "crankout") {
            out = Some(t);
        }
        if ss.gens[1] && gen_t.is_none() {
            gen_t = Some(t);
        }
    });
    b.check(
        "crank R: motored to 20% on the cart, no light-off on the starter alone",
        motor20.is_some_and(|t| t > 4.0 && t < 10.0) && max_off <= 0.251,
        format!("20% at {motor20:.1?} s, max {:.0}% with the throttle OFF", max_off * 100.0),
    );
    b.check(
        "throttle IDLE: light-off, crank switch out at 50%, R GEN on line",
        lit.is_some() && out > lit && gen_t > out && a.eng[1].run && ss.crank == Crank::Off && !a.eng[0].run,
        format!("light-off {lit:.1?} s, crank out {out:.1?} s, gen {gen_t:.1?} s, rpm {:.0}%", a.eng[1].n * 100.0),
    );
    b.check(
        "one generator up: main bus on, the other GEN dark",
        ss.bus && ss.gens[1] && !ss.gens[0],
        format!("gens {:?}", ss.gens),
    );
    start_press(&mut ss, &a, "crankL");
    let mut lit2 = None;
    let mut moved = false;
    run(&mut a, &mut ss, 40.0, |a, ss, t, _, e2| {
        if !moved && ss.cn[0] >= 0.2 {
            moved = true;
            start_press(ss, a, "thrL");
        }
        if e2.iter().any(|e| e.e == "lightoff") {
            lit2 = Some(t);
        }
    });
    b.check(
        "left engine on the cart: both at idle, both generators",
        lit2.is_some() && a.eng.iter().all(|e| e.run && e.n > 0.62) && ss.gens.iter().all(|&g| g),
        format!("rpm {:.0}/{:.0}", a.eng[0].n * 100.0, a.eng[1].n * 100.0),
    );
    start_press(&mut ss, &a, "genL");
    start_step(&mut ss, &mut a, DT, false, None);
    b.check(
        "L GEN OFF: off line (the right one carries the bus)",
        !ss.gens[0] && ss.bus,
        format!("gens {:?}", ss.gens),
    );
    start_press(&mut ss, &a, "genL");
    start_press(&mut ss, &a, "thrL");
    run(&mut a, &mut ss, 1.0, |_, _, _, _, _| {});
    b.check("L throttle OFF: the engine shuts down", !a.eng[0].run && ss.thr_off[0], format!("run {}", a.eng[0].run));
    let mut bb = deck();
    let mut sb = Start::new(false);
    start_press(&mut sb, &bb, "thrR");
    start_press(&mut sb, &bb, "crankR");
    start_step(&mut sb, &mut bb, DT, true, None);
    b.check("throttle IDLE before the crank: a wet start", sb.wet[1], format!("wet {:?}", sb.wet));
    let mut cn = deck();
    let mut sc = Start::new(false);
    cn.on_ground = false;
    cn.eas = 50.0;
    start_press(&mut sc, &cn, "crankR");
    start_step(&mut sc, &mut cn, DT, false, None);
    b.check(
        "both out, slow, airborne: crank finds no air",
        sc.cranking[1].is_none() && sc.crank == Crank::R,
        format!("air {:?}", sc.cranking[1]),
    );
    let mut dd = deck();
    let mut sd = Start::new(false);
    start_auto(&mut sd, &dd);
    let mut order = String::new();
    run(&mut dd, &mut sd, 90.0, |_, _, _, ev, _| {
        for (e, k) in ev {
            if *e == "autocrank" {
                order.push(if *k == 1 { 'R' } else { 'L' });
            }
        }
    });
    b.check(
        "auto start: R then L, both at idle, generators on, crank OFF",
        order == "RL"
            && dd.eng.iter().all(|e| e.run && e.n > 0.62)
            && sd.gens.iter().all(|&g| g)
            && sd.crank == Crank::Off
            && sd.auto.is_none(),
        format!("order {order}  rpm {:.0}/{:.0}", dd.eng[0].n * 100.0, dd.eng[1].n * 100.0),
    );
    let mut e = air(250.0, 800.0, None);
    let mut se = Start::new(true);
    se.gen_sw = [false, false];
    fly(&mut e, 0.1, |_, _| ctl0(), &sea, none);
    start_step(&mut se, &mut e, DT, false, None);
    b.check(
        "both GENs off in flight: EMERG GEN carries the essential bus",
        !se.bus && se.emerg && se.ess,
        format!("bus {} emerg {}", se.bus, se.emerg),
    );
    let mut w = air(140.0, 1500.0, None);
    w.eng[0].run = false;
    w.eng[0].n = 0.1;
    let mut sw2 = Start::new(true);
    fly(&mut w, 0.1, |_, _| ctl0(), &sea, none);
    start_press(&mut sw2, &w, "crankL");
    let mut wl = None;
    let mut hw = holder(&w, 1500.0, 140.0, 0.0);
    let mut t = 0.0;
    while t < 20.0 {
        start_step(&mut sw2, &mut w, DT, false, None);
        let c = hw.ctl(&mut w);
        let ev = w.step(DT, &c, &sea).to_vec();
        start_post(&sw2, &mut w);
        if wl.is_none() && ev.iter().any(|e| e.e == "lightoff") {
            wl = Some(t);
        }
        t += DT;
    }
    b.check(
        "airstart on the crank switch (cross-bleed): lit, crank out",
        sw2.cranking[0].is_none() && wl.is_some() && w.eng[0].run && sw2.crank == Crank::Off,
        format!("light-off {wl:.1?} s, rpm {:.0}%, wet {}", w.eng[0].n * 100.0, sw2.wet[0]),
    );
    b.done();
}

#[test]
fn stall_procedure_and_damage() {
    let mut b = Bench::new();
    let seaenv = sea();
    let mut a = air(120.0, 900.0, Some(3));
    a.eng[0].stalled = Some(true);
    a.eng[0].stall_t = Some(0.0);
    a.eng[0].clear_t = Some(0.0);
    let mut out = None;
    fly(
        &mut a,
        10.0,
        |_, _| ctl3(0.6, 0.0, 1.0),
        &seaenv,
        |_, t, ev| {
            if out.is_none() && ev.iter().any(|e| e.e == "flameout") {
                out = Some(t);
            }
        },
    );
    b.check(
        "stalled, power and the pull held: it flames out",
        out.is_some() && !a.eng[0].run,
        format!("flame-out at {out:.1?} s"),
    );
    let mut bb = air(120.0, 900.0, Some(3));
    bb.eng[1].stalled = Some(true);
    bb.eng[1].stall_t = Some(0.0);
    bb.eng[1].clear_t = Some(0.0);
    let (mut clr, mut yaw_max) = (None, 0.0f64);
    fly(
        &mut bb,
        8.0,
        |_, t| ctl3(if t < 1.5 { 0.6 } else { -0.25 }, 0.0, if t < 1.5 { 1.0 } else { 0.0 }),
        &seaenv,
        |a, t, ev| {
            yaw_max = m::max(yaw_max, a.w.z.abs());
            if clr.is_none() && ev.iter().any(|e| e.e == "stallclear") {
                clr = Some(t);
            }
        },
    );
    b.check(
        "idle + nose down: recovered, the engine still running",
        clr.is_some() && bb.eng[1].run,
        format!("cleared at {clr:.1?} s, yaw rate peak {:.0}°/s", deg(yaw_max)),
    );
    let mut dm = TomcatDamage::new(|| 0.5);
    dm.set_hp("engL", 0.3);
    b.check(
        "a damaged TF30 is easier to stall",
        dm.stall_risk(0) > 2.0 && dm.stall_risk(1) == 1.0,
        format!("risk x{:.1} / x{:.1}", dm.stall_risk(0), dm.stall_risk(1)),
    );

    let mut r = Mulberry32::new(7);
    let mut d = TomcatDamage::new(move || r.next_f64());
    let mut hits = std::collections::BTreeMap::<&str, usize>::new();
    for _ in 0..400 {
        d.reset();
        *hits.entry(d.hit(0.2, None)).or_default() += 1;
    }
    b.check(
        "hits spread over every system",
        TPARTS.iter().all(|p| hits.get(p.0).is_some_and(|&n| n > 0)),
        format!("{hits:?}"),
    );
    d.reset();
    d.set_hp("sas", 0.2);
    let md = d.mods();
    b.check(
        "stab aug shot out: the airframe flies DIRECT, the autopilot is out",
        !md.mods.fcs_ok && !md.sas_ok && d.cautions().contains(&"PITCH STAB"),
        format!("fcsOk {}  sasOk {}", md.mods.fcs_ok, md.sas_ok),
    );
    let mut a = air(160.0, 600.0, None);
    let env = Env { mods: Some(md.mods.clone()), ..sea() };
    fly(&mut a, 0.5, |_, _| ctl3(0.3, 0.0, 0.6), &env, none);
    b.check("DIRECT: the sim drops the SAS", a.cas_active == Some(false), format!("casActive {:?}", a.cas_active));
    d.reset();
    d.fire[0] = true;
    let (r1, r2) = (d.extinguish(0), d.extinguish(0));
    b.check(
        "FIRE light: one bottle per side",
        r1 == "FIRE OUT" && !d.fire[0] && r2 == "BOTTLE EMPTY" || r2 == "NO FIRE",
        format!("{r1}, then {r2}"),
    );
    d.reset();
    d.set_hp("fuel", 0.2);
    let leak = d.update(1.0);
    b.check("shot fuel tanks leak", leak > 5.0, format!("{leak:.1} kg/s"));
    b.done();
}
