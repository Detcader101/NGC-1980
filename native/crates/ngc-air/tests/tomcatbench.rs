//! tools/tomcatbench.mjs ported unchanged: the F-14A TOMCAT against published data: control signs, trim and damping,
//! the CADC sweep schedule, the envelope (stall, approach, roll, g, top speeds, sustained turn), the TF30 (spool,
//! afterburner light-off, compressor stalls), deck operations. The bench pilot is the AI's flight director
//! (units/air/fd.js, ported as ngc_air::fd). Its last check (the HORNET's jetfingerprint) is tests/jetfingerprint.rs.
//! `cargo test -p ngc-air --test tomcatbench -- --nocapture`

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Cfg, Ctl, Env, Event, KT, LB, Stores, aero_coeffs};
use ngc_air::fd::{Fd, FdOpts};
use ngc_air::tomcat::{self, SweepMode, cadc_sweep, create_tomcat_sim, loadout};
use ngc_core::jsmath as m;
use ngc_core::three::Vector3;
use std::cell::Cell;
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
    fn check(&mut self, name: &str, ok: bool, got: String, want: &str) {
        println!(
            "{}  {:<50} {}{}",
            if ok { "PASS" } else { "FAIL" },
            name,
            got,
            if want.is_empty() { String::new() } else { format!("   (want {want})") }
        );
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
#[derive(Clone, Copy, Default)]
struct C {
    pitch: f64,
    roll: f64,
    yaw: f64,
    thr: Option<f64>,
    bl: f64,
    br: f64,
}
fn ctl(o: C) -> Ctl {
    let t = o.thr.unwrap_or(0.6);
    Ctl { pitch: o.pitch, roll: o.roll, yaw: o.yaw, throttle: vec![t, t], brake_l: o.bl, brake_r: o.br }
}
#[derive(Default)]
struct AO {
    seed: Option<u32>,
    fuel: Option<f64>,
    load: Option<&'static str>,
    trim: Option<f64>,
}
/// tomcatbench `air(eas, alt, o)`
fn air(eas: f64, alt: f64, o: AO) -> Airframe {
    let mut a = create_tomcat_sim(G, None, o.seed);
    a.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, alt);
    let rho = 4.9 * m::exp(-a.pos.y / 6000.0);
    let tas = eas * (1.225 / rho).sqrt();
    a.vel = Vector3::new(0.0, 0.0, -tas);
    for e in &mut a.eng {
        e.n = 0.9;
    }
    a.fuel = o.fuel.unwrap_or(4500.0);
    a.stores = Stores::List(loadout(o.load.unwrap_or("cap")));
    a.tc.as_mut().unwrap().sweep = cadc_sweep(tas / 170.0);
    a.trim = Some(o.trim.unwrap_or(0.0));
    a
}
fn sw(a: &Airframe) -> f64 {
    a.tc.as_ref().unwrap().sweep
}
fn fly(
    a: &mut Airframe,
    secs: f64,
    mut c: impl FnMut(&mut Airframe, f64) -> Ctl,
    env: &Env,
    tick: &dyn Fn(f64),
    mut each: impl FnMut(&Airframe, f64, &[Event]),
) {
    let mut t = 0.0;
    while t < secs {
        let k = c(a, t);
        let ev = a.step(DT, &k, env).to_vec();
        tick(DT);
        each(a, t, &ev);
        if a.dead.is_some() {
            return;
        }
        t += DT;
    }
}
fn nt(_: f64) {}
fn none(_: &Airframe, _: f64, _: &[Event]) {}
/// tomcatbench `pilot()`: the AI's flight director with gmax 9
struct Pilot(Option<Fd>);
impl Pilot {
    fn new() -> Self {
        Pilot(None)
    }
    fn fd(&mut self, a: &Airframe) -> &mut Fd {
        self.0.get_or_insert_with(|| Fd::new(a, FdOpts { gmax: Some(9.0), ..FdOpts::default() }))
    }
    fn g(&mut self, a: &mut Airframe, n: f64) -> f64 {
        let fd = self.fd(a);
        fd.pitch_for(a, n, DT)
    }
    fn bank(&mut self, a: &Airframe, phi: f64) -> f64 {
        self.fd(a).roll_for(a, phi)
    }
    fn speed(&mut self, a: &Airframe, eas: f64) -> f64 {
        self.fd(a).throttle_for(a, eas, DT, true)
    }
}
fn level_g(a: &Airframe) -> f64 {
    let att = a.attitude();
    m::cos(att.0) / m::max(0.2, m::cos(att.1)) - a.vel.y * 0.08
}

#[test]
fn signs_trim_sweep() {
    let mut b = Bench::new();
    let sea = sea();
    let mut a = air(155.0, 300.0, AO::default());
    let h0 = a.heading();
    fly(&mut a, 0.8, |_, _| ctl(C { roll: 1.0, ..C::default() }), &sea, &nt, none);
    b.check("stick right rolls right", a.attitude().1 > 0.6, format!("roll {:.0}°", deg(a.attitude().1)), "");
    let mut a = air(155.0, 300.0, AO::default());
    fly(&mut a, 1.0, |_, _| ctl(C { pitch: 0.4, ..C::default() }), &sea, &nt, none);
    b.check(
        "stick aft pitches up / pulls g",
        a.attitude().0 > 0.1 && a.nz > 2.0,
        format!("pitch {:.0}° nz {:.1}", deg(a.attitude().0), a.nz),
        "",
    );
    let mut a = air(155.0, 300.0, AO::default());
    fly(&mut a, 1.0, |_, _| ctl(C { pitch: -0.4, ..C::default() }), &sea, &nt, none);
    b.check("stick forward pitches down", a.attitude().0 < -0.05, format!("pitch {:.0}°", deg(a.attitude().0)), "");
    let mut a = air(155.0, 300.0, AO::default());
    fly(&mut a, 2.0, |_, _| ctl(C { yaw: 1.0, ..C::default() }), &sea, &nt, none);
    b.check(
        "right pedal yaws nose right",
        a.heading() - h0 > 0.02 && a.beta < -0.01,
        format!("dHdg {:.1}° beta {:.1}°", deg(a.heading() - h0), deg(a.beta)),
        "",
    );

    // trim for 300 KEAS level, let go
    let mut a = air(155.0, 300.0, AO::default());
    let mut pl = Pilot::new();
    fly(
        &mut a,
        15.0,
        |a, _| {
            let p = pl.g(a, level_g(a));
            ctl(C { pitch: p, roll: pl.bank(a, 0.0), thr: Some(pl.speed(a, 155.0)), ..C::default() })
        },
        &sea,
        &nt,
        none,
    );
    a.trim = Some(a.surf.stab);
    let y0 = a.pos.y;
    let th = pl.speed(&a, 155.0);
    fly(&mut a, 15.0, |_, _| ctl(C { thr: Some(th), ..C::default() }), &sea, &nt, none);
    b.check(
        "trimmed 300 KEAS, hands off 15 s: holds altitude",
        (a.pos.y - y0).abs() < 40.0 && a.attitude().1.abs() < 0.1,
        format!(
            "dAlt {:.1} m, roll {:.1}°, AoA {:.1}°, trim {:.1}°, sweep {:.0}°",
            a.pos.y - y0,
            deg(a.attitude().1),
            deg(a.alpha),
            deg(a.trim.unwrap()),
            sw(&a)
        ),
        "",
    );
    let mut bb = air(155.0, 300.0, AO { trim: a.trim, ..AO::default() });
    bb.w = Vector3::new(0.5, 0.3, 0.2);
    fly(&mut bb, 6.0, |_, _| ctl(C { thr: Some(th), ..C::default() }), &sea, &nt, none);
    let ws = bb.w.x.abs() + bb.w.y.abs() + bb.w.z.abs();
    b.check("disturbed rates damp out (SAS)", ws < 0.06, format!("|w| {ws:.3}"), "");

    // CADC
    let s: Vec<String> = [0.3, 0.6, 0.75, 0.85, 0.95, 1.1].iter().map(|&x| format!("{:.0}", cadc_sweep(x))).collect();
    b.check(
        "program: M 0.3 / 0.6 / 0.75 / 0.85 / 0.95 / 1.1",
        cadc_sweep(0.3) == 20.0 && (cadc_sweep(0.75) - 37.5).abs() < 0.1 && cadc_sweep(1.1) == 68.0,
        format!("{}°", s.join(" / ")),
        "20 / 23 / 38 / 55 / 64 / 68",
    );
    let mut a = air(240.0, 300.0, AO::default());
    {
        let tc = a.tc.as_mut().unwrap();
        tc.sweep = 20.0;
        tc.sweep_mode = SweepMode::Manual;
        tc.sweep_cmd = 68.0;
    }
    let mut t68: Option<f64> = None;
    fly(
        &mut a,
        5.0,
        |_, _| ctl(C { thr: Some(0.8), pitch: 0.02, ..C::default() }),
        &sea,
        &nt,
        |a, t, _| {
            if t68.is_none() && sw(a) > 67.9 {
                t68 = Some(t);
            }
        },
    );
    b.check("sweeps 20° -> 68° at 15°/s", t68.is_some_and(|t| t > 3.0 && t < 3.5), format!("{t68:.2?} s"), "3.2 s");
    let mut f = air(105.0, 300.0, AO::default());
    f.flap_sel = 2;
    f.tc.as_mut().unwrap().sweep_mode = SweepMode::Manual;
    f.tc.as_mut().unwrap().sweep_cmd = 50.0;
    fly(&mut f, 6.0, |_, _| ctl(C { thr: Some(0.6), ..C::default() }), &sea, &nt, none);
    b.check("flaps down lock the wings at 20°", sw(&f) < 20.5, format!("{:.1}°", sw(&f)), "");
    let mut h = air(240.0, 300.0, AO::default());
    h.tc.as_mut().unwrap().sweep_mode = SweepMode::Manual;
    h.tc.as_mut().unwrap().sweep_cmd = 20.0;
    fly(&mut h, 4.0, |_, _| ctl(C { thr: Some(0.8), ..C::default() }), &sea, &nt, none);
    b.check(
        "manual: no forward of the program",
        sw(&h) >= cadc_sweep(h.mach) - 1.0,
        format!("{:.0}° at M {:.2}", sw(&h), h.mach),
        "",
    );
    b.done();
}

#[test]
fn envelope() {
    let mut b = Bench::new();
    let sea = sea();
    let mut a = air(76.0, 600.0, AO { fuel: Some(3500.0), ..AO::default() });
    let (mut min_e, mut max_a) = (999.0f64, 0.0f64);
    let mut pl = Pilot::new();
    fly(
        &mut a,
        30.0,
        |a, _| {
            let n = m::cos(a.attitude().0) + clamp((600.0 - a.pos.y) * 0.02 - a.vel.y * 0.12, -0.6, 0.8);
            let p = pl.g(a, n);
            ctl(C { pitch: p, roll: pl.bank(a, 0.0), thr: Some(0.0), ..C::default() })
        },
        &sea,
        &nt,
        |a, _, _| {
            if a.vel.y.abs() < 1.5 {
                min_e = m::min(min_e, a.eas);
            }
            max_a = m::max(max_a, a.alpha);
        },
    );
    b.check(
        "1 g minimum speed clean, 20°, 24.3 t",
        min_e * KT > 100.0 && min_e * KT < 135.0,
        format!("{:.0} KEAS, max AoA {:.0}°, mass {:.1} t", min_e * KT, deg(max_a), a.mass() / 1000.0),
        "~115-125 kt",
    );
    // approach: 15 units at 51,800 lb
    let aa = 10.5 * PI / 180.0;
    let ms = 51800.0 / LB;
    let mut k0 = create_tomcat_sim(G, None, None);
    k0.tc.as_mut().unwrap().sweep = 20.0;
    let k = tomcat::aero_at(&mut k0);
    let c = aero_coeffs(
        &k,
        aa,
        0.0,
        0.2,
        &Cfg { flap: 1.0, lef: 0.85, gear: 1.0, brake: 0.0, stab: 0.03, rud: 0.0, stores: 3.0 },
    );
    let qs = ms * G * m::cos(3.5 * PI / 180.0) / c.cl / tomcat::S;
    let eas = (2.0 * qs / 1.225).sqrt();
    b.check(
        "on-speed approach 15 units, 51,800 lb",
        eas * KT > 120.0 && eas * KT < 145.0,
        format!("{:.0} KEAS, L/D {:.1}", eas * KT, c.cl / c.cd),
        "~130-135 kt",
    );
    let mut r = air(180.0, 300.0, AO::default());
    let mut pmax = 0.0f64;
    fly(
        &mut r,
        2.0,
        |_, _| ctl(C { roll: 1.0, thr: Some(0.8), ..C::default() }),
        &sea,
        &nt,
        |r, _, _| pmax = m::max(pmax, r.w.x),
    );
    b.check(
        "max roll rate at 350 KEAS",
        deg(pmax) > 130.0 && deg(pmax) < 220.0,
        format!("{:.0}°/s at sweep {:.0}°", deg(pmax), sw(&r)),
        "~150-180°/s",
    );
    let mut r2 = air(260.0, 300.0, AO::default());
    let mut pmax = 0.0f64;
    fly(
        &mut r2,
        2.0,
        |_, _| ctl(C { roll: 1.0, thr: Some(1.0), ..C::default() }),
        &sea,
        &nt,
        |r, _, _| pmax = m::max(pmax, r.w.x),
    );
    b.check(
        "roll rate at 500 KEAS, wings swept (no spoilers)",
        deg(pmax) > 60.0 && deg(pmax) < 180.0,
        format!("{:.0}°/s at sweep {:.0}°", deg(pmax), sw(&r2)),
        "less than wings-forward",
    );
    let mut p = air(205.0, 300.0, AO::default());
    let mut nmax = 0.0f64;
    fly(
        &mut p,
        2.5,
        |_, _| ctl(C { pitch: 1.0, thr: Some(1.0), ..C::default() }),
        &sea,
        &nt,
        |p, _, _| nmax = m::max(nmax, p.nz),
    );
    b.check(
        "full aft stick at 400 KEAS: more than 7.5 g (no limiter)",
        nmax > 7.5 && nmax < 13.0,
        format!("{nmax:.1} g"),
        "> 7.5 g, overstress possible",
    );
    let mut p2 = air(205.0, 300.0, AO::default());
    let mut nmax = 0.0f64;
    let mut pl2 = Pilot::new();
    fly(
        &mut p2,
        4.0,
        |a, _| ctl(C { pitch: pl2.g(a, 6.5), thr: Some(1.0), ..C::default() }),
        &sea,
        &nt,
        |p, _, _| nmax = m::max(nmax, p.nz),
    );
    b.check(
        "a pilot holding 6.5 g gets it without overshoot",
        nmax > 6.2 && nmax < 7.5,
        format!("{nmax:.2} g peak"),
        "",
    );
    for (thr, lo, hi, label) in [(0.79, 0.82, 0.97, "MIL"), (1.0, 1.1, 1.3, "MAX AB")] {
        let mut t = air(250.0, 200.0, AO { load: Some("clean"), ..AO::default() });
        let mut pl = Pilot::new();
        fly(
            &mut t,
            150.0,
            |a, _| {
                let n = 1.0 + clamp((200.0 - a.pos.y) * 0.02 - a.vel.y * 0.05, -0.5, 0.5);
                let p = pl.g(a, n);
                ctl(C { thr: Some(thr), pitch: p, roll: pl.bank(a, 0.0), ..C::default() })
            },
            &sea,
            &nt,
            none,
        );
        b.check(
            &format!("top speed {label} low level (clean)"),
            t.mach > lo && t.mach < hi,
            format!("M {:.2}  {:.0} KEAS  sweep {:.0}°", t.mach, t.eas * KT, sw(&t)),
            "",
        );
    }
    let mut s = air(180.0, 450.0, AO::default());
    let mut ps = Pilot::new();
    let (mut gs, mut gi, mut g_avg, mut n_avg) = (4.5f64, 4.5f64, 0.0, 0.0);
    fly(
        &mut s,
        80.0,
        |s, t| {
            gi = clamp(gi + (s.eas - 180.0) * 0.006 * DT, 1.5, 8.0);
            gs = clamp(gi + (s.eas - 180.0) * 0.05, 1.5, 8.0);
            if t > 50.0 {
                g_avg += s.nz;
                n_avg += 1.0;
            }
            let ph = m::acos(m::min(1.0, m::cos(s.attitude().0) / gs))
                + clamp(s.vel.y * 0.04 + (s.pos.y - 450.0) * 0.003, -0.2, 0.2);
            let roll = ps.bank(s, ph);
            let pitch = ps.g(s, gs);
            ctl(C { thr: Some(1.0), roll, pitch, ..C::default() })
        },
        &sea,
        &nt,
        none,
    );
    g_avg /= n_avg;
    b.check(
        "sustained turn max AB 350 KEAS",
        g_avg > 5.0 && g_avg < 7.0 && (s.eas - 180.0).abs() < 8.0,
        format!("{g_avg:.1} g at {:.0} KEAS, alt {:.0} m, sweep {:.0}°", s.eas * KT, s.pos.y, sw(&s)),
        "F-14A ~5.5-6.5 g at SL",
    );
    b.done();
}

#[test]
fn tf30() {
    let mut b = Bench::new();
    let sea = sea();
    let mut a = air(150.0, 300.0, AO::default());
    for e in &mut a.eng {
        e.n = 0.68;
    }
    let (mut t95, mut tab) = (None::<f64>, None::<f64>);
    fly(
        &mut a,
        12.0,
        |_, _| ctl(C { thr: Some(1.0), ..C::default() }),
        &sea,
        &nt,
        |a, t, _| {
            if t95.is_none() && a.eng[0].n > 0.95 {
                t95 = Some(t);
            }
            if tab.is_none() && a.eng[0].ab > 0.5 {
                tab = Some(t);
            }
        },
    );
    let (t95v, tabv) = (t95.unwrap_or(f64::NAN), tab.unwrap_or(f64::NAN));
    b.check("spool idle -> 95% (slow TF30)", t95v > 3.0 && t95v < 8.0, format!("{t95v:.1} s"), "~4-7 s");
    b.check(
        "afterburner lights late (zones)",
        tabv - t95v > 1.0,
        format!("half AB {:.1} s after 95%", tabv - t95v),
        "",
    );
    let mut ff = air(150.0, 300.0, AO::default());
    ff.fuel = 4000.0;
    fly(&mut ff, 10.0, |_, _| ctl(C { thr: Some(0.79), ..C::default() }), &sea, &nt, none);
    let mil = ff.eng[0].ff;
    fly(&mut ff, 6.0, |_, _| ctl(C { thr: Some(1.0), ..C::default() }), &sea, &nt, none);
    let ab = ff.eng[0].ff;
    b.check(
        "fuel flow MIL / max AB per engine",
        mil > 0.8 && mil < 1.4 && ab > 5.0 && ab < 8.0,
        format!("{:.0} / {:.0} lb/h", mil * 3600.0 * LB, ab * 3600.0 * LB),
        "~8,500 / 58,000 lb/h",
    );
    let mut n = air(170.0, 300.0, AO { seed: Some(7), ..AO::default() });
    let mut stalls = 0;
    let mut pn = Pilot::new();
    fly(
        &mut n,
        60.0,
        |a, t| {
            let roll = pn.bank(a, m::sin(t * 0.2) * 1.0);
            let nn = 1.0 / m::max(0.3, m::cos(a.attitude().1));
            let pitch = pn.g(a, nn);
            ctl(C { thr: Some(0.7 + 0.25 * m::sin(t * 0.3)), roll, pitch, ..C::default() })
        },
        &sea,
        &nt,
        |_, _, ev| stalls += ev.iter().filter(|e| e.e == "compstall").count(),
    );
    b.check("no compressor stalls in normal flight (60 s)", stalls == 0, format!("{stalls} stalls"), "");
    let (mut ns, mut flame) = (0, 0);
    for seed in 1..=4 {
        let mut h = air(140.0, 900.0, AO { seed: Some(seed), ..AO::default() });
        fly(
            &mut h,
            30.0,
            |_, t| ctl(C { thr: Some(1.0), pitch: 1.0, yaw: if t > 3.0 { 0.6 } else { 0.0 }, ..C::default() }),
            &sea,
            &nt,
            |_, _, ev| {
                for e in ev {
                    if e.e == "compstall" {
                        ns += 1;
                    }
                    if e.e == "flameout" {
                        flame += 1;
                    }
                }
            },
        );
    }
    b.check(
        "high AoA + sideslip at full power: compressor stalls",
        ns >= 2,
        format!("{ns} stalls in 4 x 30 s, {flame} flame-outs"),
        "the TF30 reputation",
    );
    let mut c = air(150.0, 600.0, AO { seed: Some(3), ..AO::default() });
    c.eng[0].stalled = Some(true);
    c.eng[0].stall_t = Some(0.0);
    c.eng[0].clear_t = Some(0.0);
    let mut cleared = None;
    fly(
        &mut c,
        6.0,
        |_, _| ctl(C { thr: Some(0.0), pitch: -0.1, ..C::default() }),
        &sea,
        &nt,
        |_, t, ev| {
            if cleared.is_none() && ev.iter().any(|e| e.e == "stallclear") {
                cleared = Some(t);
            }
        },
    );
    b.check(
        "stall clears at idle, nose down",
        cleared.is_some() && c.eng[0].run,
        format!("cleared after {cleared:.1?} s"),
        "",
    );
    b.done();
}

#[derive(Clone, Copy)]
struct Ship {
    x: f64,
    z: f64,
    yaw: f64,
    speed: f64,
}
struct World(Cell<Ship>);
impl World {
    fn loc(&self, x: f64, z: f64) -> [f64; 2] {
        let c = self.0.get();
        let (dx, dz, co, si) = (x - c.x, z - c.z, m::cos(c.yaw), m::sin(c.yaw));
        [dx * co - dz * si, dx * si + dz * co]
    }
    fn on_deck(&self, x: f64, z: f64) -> bool {
        let [lx, lz] = self.loc(x, z);
        let mut hw = 14.0 * 0.97;
        if lz < -44.0 {
            hw *= m::max(0.0, (lz + 66.0) / 22.0);
        }
        lx.abs() < hw && lz > -66.0 && lz < 60.0
    }
    fn tick(&self, dt: f64) {
        let mut c = self.0.get();
        c.x += -m::sin(c.yaw) * c.speed * dt;
        c.z += -m::cos(c.yaw) * c.speed * dt;
        self.0.set(c);
    }
}
fn in_world<R>(w: &World, f: impl FnOnce(&Env) -> R) -> R {
    let gy = |x: f64, z: f64| if w.on_deck(x, z) { 8.0 } else { 0.0 };
    let water = |x: f64, z: f64| !w.on_deck(x, z);
    let sv = |x: f64, z: f64| {
        let c = w.0.get();
        if w.on_deck(x, z) {
            Some(SurfVel {
                vx: -m::sin(c.yaw) * c.speed,
                vy: 0.0,
                vz: -m::cos(c.yaw) * c.speed,
                w: 0.0,
                cx: c.x,
                cz: c.z,
            })
        } else {
            None
        }
    };
    let carrier = || {
        let c = w.0.get();
        Some(Carrier { x: c.x, z: c.z, yaw: c.yaw, deck: 8.0, deck_at: None, att: None, land_ang: None })
    };
    f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods: None })
}

#[test]
fn deck() {
    let mut b = Bench::new();
    let w = World(Cell::new(Ship { x: 0.0, z: 0.0, yaw: 0.0, speed: 6.0 }));
    let mut c = create_tomcat_sim(G, None, None);
    c.reset(0.0, 8.0, 0.0, 0.0, true, false, 0.0, 0.0);
    c.cat_x = -7.0;
    let (mut shot, mut end, mut min_y) = (0.0, None::<(f64, f64)>, 1e9f64);
    let ended = Cell::new(false);
    in_world(&w, |env| {
        c.attach_cat(env);
        fly(
            &mut c,
            16.0,
            |c, t| {
                ctl(C {
                    thr: Some(if t < 0.5 { 0.3 } else { 1.0 }),
                    pitch: if ended.get() { clamp((0.2 - c.attitude().0) * 2.0, -0.5, 0.5) } else { 0.0 },
                    ..C::default()
                })
            },
            env,
            &|dt| w.tick(dt),
            |c, t, ev| {
                for e in ev {
                    if e.e == "catshot" {
                        shot = t;
                    }
                    if e.e == "catend" {
                        end = Some((e.val.unwrap(), c.eas));
                        ended.set(true);
                    }
                }
                if end.is_some() {
                    min_y = m::min(min_y, c.pos.y);
                }
            },
        );
    });
    b.check(
        "cat shot after the run-up (MIL + zone 5)",
        shot > 3.0 && shot < 10.0,
        format!("fired at {shot:.1} s, mass {:.1} t", c.mass() / 1000.0),
        "",
    );
    b.check(
        "end of stroke speed",
        end.is_some_and(|e| e.1 * KT > 150.0),
        end.map_or("no shot".into(), |e| format!("{:.1} m/s over deck, {:.0} KEAS", e.0, e.1 * KT)),
        "> approach speed",
    );
    b.check(
        "flies away from the bow",
        c.dead.is_none() && min_y > 4.0 && c.vel.y > 0.0,
        format!("dead {:?}  min height {min_y:.1}  vs {:.1} m/s  alt {:.0}", c.dead, c.vel.y, c.pos.y),
        "",
    );

    let w2 = World(Cell::new(Ship { x: 0.0, z: 0.0, yaw: 0.0, speed: 6.0 }));
    let mut l = create_tomcat_sim(G, None, None);
    l.reset(0.0, 0.0, 0.0, 0.0, true, true, 0.0, 0.0);
    l.land_x = -5.0;
    l.gear = 1.0;
    l.gear_cmd = 1.0;
    l.flap_sel = 2;
    l.surf.flap = 1.0;
    l.hook = 1.0;
    l.hook_cmd = 1.0;
    l.fuel = 2500.0;
    l.stores = Stores::List(loadout("cap")[..2].to_vec());
    l.tc.as_mut().unwrap().sweep = 20.0;
    let aim_z = 41.0 - tomcat::HOOK_TIP[2];
    let gs = 3.5 * PI / 180.0;
    let dist = 450.0;
    let aoa = 10.5 * PI / 180.0;
    l.pos = Vector3::new(-5.0, 8.0 + 2.4 + m::tan(gs) * dist, aim_z + dist);
    l.vel = Vector3::new(0.0, -m::tan(gs) * 28.0, -34.0);
    for e in &mut l.eng {
        e.n = 0.85;
    }
    let (mut trap, mut td) = (None::<(usize, f64)>, None::<(f64, f64)>);
    let trapped = Cell::new(false);
    let mut thr_i = 0.55;
    let mut pl = Pilot::new();
    in_world(&w2, |env| {
        fly(
            &mut l,
            40.0,
            |l, _| {
                if trapped.get() {
                    let held0 = l.wire.is_some_and(|w| w.held == 0.0);
                    let wb = if l.wire.is_some() { 0.0 } else { 1.0 };
                    return ctl(C { thr: Some(if held0 { 0.8 } else { 0.0 }), bl: wb, br: wb, ..C::default() });
                }
                if l.on_ground {
                    return ctl(C { thr: Some(0.8), ..C::default() });
                }
                let [lx, lz] = w2.loc(l.pos.x, l.pos.z);
                let r = lz - aim_z;
                let y_des = 8.0 + 2.4 + m::tan(gs) * m::max(0.0, r);
                let vy_des = -m::tan(gs) * 28.0 + 0.25 * (y_des - l.pos.y);
                let aerr = l.alpha - aoa;
                thr_i = clamp(thr_i + aerr * 0.8 * DT, 0.0, 0.79);
                let n = m::cos(l.attitude().0) + 0.12 * (vy_des - l.vel.y);
                let pitch = pl.g(l, n);
                ctl(C {
                    thr: Some(clamp(thr_i + aerr * 3.0, 0.0, 1.0)),
                    pitch,
                    roll: clamp((-(lx + 5.0) * 0.01 - l.vel.x * 0.04 - l.attitude().1) * 1.5 - l.w.x * 0.2, -1.0, 1.0),
                    ..C::default()
                })
            },
            env,
            &|dt| w2.tick(dt),
            |l, _, ev| {
                for e in ev {
                    if e.e == "trap" {
                        trap = Some((e.wire.unwrap(), e.val.unwrap()));
                        trapped.set(true);
                    }
                    if e.e == "touchdown" && td.is_none() {
                        td = Some((l.vel.y, l.eas));
                    }
                }
            },
        );
    });
    let [_, lz_end] = w2.loc(l.pos.x, l.pos.z);
    b.check(
        "touchdown sink rate",
        td.is_some_and(|t| t.0 > -6.0 && t.0 < -0.5),
        td.map_or("none".into(), |t| format!("{:.1} m/s at {:.0} KEAS", t.0, t.1 * KT)),
        "",
    );
    b.check(
        "hook catches a wire",
        trap.is_some(),
        trap.map_or(format!("no trap, dead={:?}", l.dead), |t| format!("wire {} at {:.1} m/s", t.0, t.1)),
        "",
    );
    b.check(
        "stops on the deck, wire released at idle",
        l.dead.is_none() && trap.is_some() && lz_end > -40.0 && l.on_ground && l.wire.is_none(),
        format!("stopped at deck z {lz_end:.1}"),
        "",
    );
    b.done();
}
