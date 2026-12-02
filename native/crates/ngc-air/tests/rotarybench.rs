//! tools/mv22bench.mjs, tools/waspbench.mjs and tools/rotarycontactbench.mjs ported unchanged: the MV-22B (flown by
//! the tilt-rotor pilot), the RW-3 WASP (flown by rotary/pilot.js with WASP_PILOT), and the deep-contact regression for
//! all three AI rotorcraft. `cargo test -p ngc-air --test rotarybench -- --nocapture`

use ngc_air::rotary::ch46::{self, Ch46};
use ngc_air::rotary::mv22::{Ctl as MCtl, Env as MEnv, HP, KT, MV22_PILOT, Mv22, spec as MV};
use ngc_air::rotary::pilot::{Cmd, Pilot, State, state_of};
use ngc_air::rotary::rb::Ground;
use ngc_air::rotary::tiltpilot::{TiltCmd, TiltCtl, TiltPilot, nac_for};
use ngc_air::rotary::wasp::{Ctl as WCtl, Env as WEnv, WASP_PILOT, Wasp, spec as WS};
use ngc_core::jsmath as m;
use std::f64::consts::PI;

const DT: f64 = 1.0 / 60.0;
const FPM: f64 = 196.85;
const LB: f64 = 2.20462;
fn deg(r: f64) -> f64 {
    r * 180.0 / PI
}
fn rad(d: f64) -> f64 {
    d * PI / 180.0
}
fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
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
        println!("{}  {name:<56} {got}", if ok { "PASS" } else { "FAIL" });
        if ok { self.pass += 1 } else { self.fail.push(name.into()) }
    }
    fn done(self) {
        println!("\n{} passed, {} failed", self.pass, self.fail.len());
        assert!(self.fail.is_empty(), "failed: {:?}", self.fail);
    }
}
fn flat(g: f64) -> Ground<'static> {
    let gy: &'static dyn Fn(f64, f64) -> f64 = match g {
        0.0 => &|_, _| 0.0,
        _ => &|_, _| -800.0,
    };
    Ground { ground_y: gy, water: Some(&|_, _| false), surf_vel: None }
}
fn msea() -> MEnv<'static> {
    MEnv { ground: flat(-800.0), mods: None, rho: Some(1.225), floats: false }
}
fn mland() -> MEnv<'static> {
    MEnv { ground: flat(0.0), mods: None, rho: Some(1.225), floats: false }
}

// ------------------------------------------------------------------------------------------------ MV-22
struct MA {
    s: Mv22,
    p: TiltPilot,
    st: State,
}
#[derive(Default)]
struct MO {
    kt: f64,
    nac: Option<f64>,
    gw: Option<f64>,
}
fn mk(o: MO) -> MA {
    let mut s = Mv22::new(9.81);
    let nac = o.nac.unwrap_or_else(|| nac_for(o.kt, 151.0));
    if let Some(gw) = o.gw {
        s.payload = gw - (MV::EMPTY + MV::CREW + s.fuel_kg);
    }
    s.reset([0.0, 600.0, 0.0], 0.0, false, None, nac);
    s.body.vel[2] = -o.kt / KT;
    s.gear = if o.kt > 80.0 { 0.0 } else { 1.0 };
    s.gear_cmd = s.gear;
    let mut p = TiltPilot::new(MV22_PILOT);
    p.reset(&s, 0.5);
    MA { s, p, st: State::default() }
}
fn tctl(c: TiltCtl) -> MCtl {
    MCtl {
        tcl: Some(c.tcl),
        lon: Some(c.lon),
        lat: Some(c.lat),
        ped: Some(c.ped),
        nac: Some(c.nac),
        gear: Some(c.gear),
        flap: Some(c.flap),
        ..MCtl::default()
    }
}
#[derive(Clone, Copy, Debug, Default)]
struct MAvg {
    tcl: f64,
    pitch: f64,
    roll: f64,
    nac: f64,
    shp: f64,
    t: f64,
    rpm: f64,
    kt: f64,
    vy: f64,
    dl: f64,
    wing: f64,
    alpha: f64,
}
fn mrun(
    a: &mut MA,
    secs: f64,
    mut step: impl FnMut(&mut MA, f64) -> MCtl,
    env: &MEnv,
    last: f64,
    mut each: impl FnMut(&MA, f64),
) -> MAvg {
    let (mut acc, mut n, mut t) = (MAvg::default(), 0.0, 0.0);
    while t < secs {
        let c = step(a, t);
        a.s.step(DT, &c, env);
        each(a, t);
        if t > secs - last {
            n += 1.0;
            acc.tcl += a.s.c.tcl;
            acc.pitch += deg(a.st.pitch);
            acc.roll += deg(a.st.roll);
            acc.nac += deg(a.s.nac);
            acc.shp += (a.s.r_r.power + a.s.r_l.power) / HP;
            acc.t += a.s.r_r.t + a.s.r_l.t;
            acc.rpm += a.s.rpm();
            acc.kt += a.st.vf * KT;
            acc.vy += a.st.vy;
            acc.dl += a.s.download;
            acc.wing += a.s.wing_l;
            acc.alpha += deg(a.s.alpha);
        }
        if a.s.dead.is_some() {
            return MAvg::default();
        }
        t += DT;
    }
    for x in [
        &mut acc.tcl,
        &mut acc.pitch,
        &mut acc.roll,
        &mut acc.nac,
        &mut acc.shp,
        &mut acc.t,
        &mut acc.rpm,
        &mut acc.kt,
        &mut acc.vy,
        &mut acc.dl,
        &mut acc.wing,
        &mut acc.alpha,
    ] {
        *x /= n;
    }
    acc
}
fn mtrim(a: &mut MA, kt: f64, secs: f64, nac: Option<f64>) -> MAvg {
    let env = msea();
    mrun(
        a,
        secs,
        |a, _| {
            a.st = state_of(&a.s.body);
            let st = a.st;
            let cmd = TiltCmd {
                vx: Some(0.0),
                vz: Some(-kt / KT),
                vy: Some(0.0),
                hdg: Some(0.0),
                agl: Some(600.0),
                nac,
                ..TiltCmd::default()
            };
            tctl(a.p.step(&st, DT, &cmd, &a.s))
        },
        &env,
        6.0,
        |_, _| {},
    )
}

#[test]
fn mv22_signs_and_hover() {
    let mut t = T::new();
    let resp = |kt: f64, md: &dyn Fn(&mut MCtl)| {
        let mut a = mk(MO { kt, ..MO::default() });
        mtrim(&mut a, kt, 30.0, None);
        let mut c = tctl(a.p.ctl);
        md(&mut c);
        let s0 = state_of(&a.s.body);
        mrun(&mut a, 0.8, |_, _| c, &msea(), 0.0, |_, _| {});
        (s0, state_of(&a.s.body))
    };
    let add = |x: Option<f64>, d: f64| Some(x.unwrap() + d);
    for (kt, mode) in [(0.0, "helicopter"), (240.0, "airplane")] {
        let (_, s1) = resp(kt, &|c| c.lon = add(c.lon, 0.3));
        t.check(&format!("{mode}: stick aft -> nose up"), s1.q > 0.02, format!("q {:.1} deg/s", deg(s1.q)));
        let (_, s1) = resp(kt, &|c| c.lat = add(c.lat, 0.3));
        t.check(&format!("{mode}: stick right -> roll right"), s1.p > 0.03, format!("p {:.1} deg/s", deg(s1.p)));
        let (_, s1) = resp(kt, &|c| c.ped = add(c.ped, 0.3));
        t.check(&format!("{mode}: right pedal -> nose right"), s1.r > 0.01, format!("r {:.1} deg/s", deg(s1.r)));
    }
    let (_, s1) = resp(0.0, &|c| c.tcl = add(c.tcl, 0.08));
    t.check("helicopter: thrust lever up -> climbs", s1.vy > 0.5, format!("vy {:.2} m/s", s1.vy));
    // hover
    let gw = 47500.0 / LB;
    let mut a = mk(MO { gw: Some(gw), ..MO::default() });
    let h = mtrim(&mut a, 0.0, 40.0, None);
    let dld = gw * LB / 2268.0;
    let tr = h.t / 2.0;
    let ar = PI * m::pow(MV::R, 2.0);
    let pid = 2.0 * tr * (tr / (2.0 * 1.225 * ar)).sqrt();
    let fm = pid / (h.shp * HP);
    t.check("disc loading at 47,500 lb", (dld - MV::PUB_DL).abs() < 0.3, format!("{dld:.1} lb/ft2"));
    t.check("hover power within the two engines", h.shp < 2.0 * 6150.0 && h.shp > 6000.0, format!("{:.0} shp", h.shp));
    t.check("proprotor figure of merit in the hover", fm > 0.68 && fm < 0.82, format!("{fm:.2}"));
    t.check(
        "wing download in the hover",
        h.dl / h.t > 0.07 && h.dl / h.t < 0.14,
        format!("{:.1}% of thrust", 100.0 * h.dl / h.t),
    );
    t.check(
        "hover attitude near level",
        h.pitch.abs() < 5.0 && h.roll.abs() < 1.0,
        format!("pitch {:.1}, roll {:.1} deg", h.pitch, h.roll),
    );
    t.done();
}

#[test]
fn mv22_corridor_and_performance() {
    let mut t = T::new();
    let (mut worst, mut ok) = (0.0f64, true);
    for kt in [0.0, 40.0, 80.0, 110.0, 140.0, 170.0, 200.0, 230.0, 260.0] {
        let mut a = mk(MO { kt, ..MO::default() });
        let r = mtrim(&mut a, kt, 55.0, None);
        let cor = a.s.corridor(r.nac);
        println!(
            "    {kt:>4}  {:>5.0}  {:>6.1}  {:>5.1}  {:>5.2}  {:>5.0}  {:>5.0}  {:>6.0}  {:.2}",
            r.nac,
            r.pitch,
            r.alpha,
            r.tcl,
            r.shp,
            r.rpm * 412.0,
            r.wing / 1000.0,
            r.vy
        );
        let in_cor = kt >= cor.min - 3.0 && kt <= cor.max + 3.0;
        let held = (r.kt - kt).abs() < 3.0 && r.vy.abs() < 0.5 && r.pitch.abs() < 12.0 && r.tcl < 0.99;
        if !in_cor || !held {
            ok = false;
        }
        worst = m::max(worst, r.pitch.abs());
    }
    t.check("trims level at every speed, inside the corridor", ok, format!("max |pitch| {worst:.1} deg"));
    let mut vmax = 0.0;
    for kt in [250.0, 260.0, 270.0, 280.0, 290.0, 300.0, 310.0] {
        let mut a = mk(MO { kt, nac: Some(0.0), ..MO::default() });
        let r = mtrim(&mut a, kt, 45.0, Some(0.0));
        if r.tcl < 0.98 && (r.kt - kt).abs() < 3.0 {
            vmax = kt;
        }
    }
    t.check("max level speed, sea level, full power", (vmax - MV::PUB_VMAX).abs() <= 15.0, format!("{vmax} kt"));
    let mut a = mk(MO { kt: 154.0, nac: Some(0.0), gw: Some(MV::MTOW_V) });
    let mut p_i = 0.1;
    let c = mrun(
        &mut a,
        40.0,
        |a, _| {
            a.st = state_of(&a.s.body);
            let e = a.st.vf * KT - 154.0;
            p_i = clamp(p_i + e * 0.0015 * DT, -0.1, 0.4);
            let st = a.st;
            let cmd = TiltCmd {
                vx: Some(0.0),
                vz: Some(-154.0 / KT),
                vy: Some(0.0),
                hdg: Some(0.0),
                agl: Some(600.0),
                nac: Some(0.0),
                pitch: Some(clamp(p_i + e * 0.01, -0.1, 0.45)),
                ..TiltCmd::default()
            };
            let mut k = a.p.step(&st, DT, &cmd, &a.s);
            k.tcl = 0.72;
            a.p.ctl.tcl = 0.72; // the JS returns P.ctl itself: k aliases it
            tctl(k)
        },
        &msea(),
        8.0,
        |_, _| {},
    );
    let fpm = c.vy * FPM;
    t.check(
        "climb, airplane mode, 154 KCAS, max continuous, 52,600 lb",
        fpm >= MV::PUB_ROC[0] * 0.9 && fpm <= MV::PUB_ROC[1] * 1.15,
        format!("{fpm:.0} fpm at {:.0} kt", c.kt),
    );
    let mut s1 = Mv22::new(9.81);
    s1.payload = MV::GROSS - (MV::EMPTY + MV::CREW + s1.fuel_kg);
    t.check(
        "flapped wing stall at 39,500 lb vs published stall speed",
        s1.v_stall() > 100.0 && s1.v_stall() < 150.0,
        format!("{:.0} kt", s1.v_stall()),
    );
    t.done();
}

#[test]
fn mv22_conversion_and_ground() {
    let mut t = T::new();
    let mut a = mk(MO::default());
    a.s.nac_cmd = 0.0;
    let mut t0 = 0.0;
    let c = MCtl { tcl: Some(0.69), nac: Some(0.0), ..MCtl::default() };
    mrun(
        &mut a,
        20.0,
        |_, _| c,
        &msea(),
        0.0,
        |a, tt| {
            if t0 == 0.0 && a.s.nac < rad(0.5) {
                t0 = tt;
            }
        },
    );
    t.check("conversion 90 -> 0 deg nacelles", t0 > 10.0 && t0 < 14.0, format!("{t0:.1} s"));
    let mut b = mk(MO { kt: 240.0, nac: Some(0.0), ..MO::default() });
    let rb = mtrim(&mut b, 240.0, 30.0, Some(0.0));
    let mut h = mk(MO::default());
    let rh = mtrim(&mut h, 0.0, 20.0, None);
    t.check(
        "rotor speed: 412 rpm helicopter, 333 rpm airplane",
        (rh.rpm * 412.0 - 412.0).abs() < 6.0 && (rb.rpm * 412.0 - 333.0).abs() < 6.0,
        format!("{:.0} / {:.0} rpm", rh.rpm * 412.0, rb.rpm * 412.0),
    );
    let mut e = mk(MO { kt: 200.0, nac: Some(0.0), ..MO::default() });
    mtrim(&mut e, 200.0, 25.0, Some(0.0));
    e.s.eng[0].ok = false;
    let re = mtrim(&mut e, 200.0, 35.0, Some(0.0));
    t.check(
        "one engine out at 200 kt: both rotors still turn, level flight",
        re.vy.abs() < 1.0 && re.rpm > 0.77 && re.roll.abs() < 3.0,
        format!("vy {:.2} m/s, {:.0} rpm, roll {:.1}", re.vy, re.rpm * 412.0, re.roll),
    );
    let env = mland();
    let mut s = Mv22::new(9.81);
    s.reset([2.0, 0.0, 3.0], 0.3, true, Some(&env.ground), 90.0);
    s.step(DT, &MCtl { tcl: Some(0.0), ..MCtl::default() }, &env);
    let p0 = s.body.pos;
    let c1 = MCtl { tcl: Some(0.0), nac: Some(90.0), gear: Some(1.0), ..MCtl::default() };
    let mut tt = 0.0;
    while tt < 10.0 {
        s.step(DT, &c1, &env);
        if s.dead.is_some() {
            break;
        }
        tt += DT;
    }
    let drift = m::hypot2(s.body.pos[0] - p0[0], s.body.pos[2] - p0[2]);
    t.check(
        "parked, rotors turning: holds still on its wheels",
        s.landed && drift < 0.1,
        format!("drift {drift:.3} m, CG {:.2} m", s.body.pos[1]),
    );
    let c2 = MCtl { tcl: Some(0.0), nac: Some(0.0), gear: Some(1.0), ..MCtl::default() };
    let mut tt = 0.0;
    while tt < 6.0 {
        s.step(DT, &c2, &env);
        if s.dead.is_some() {
            break;
        }
        tt += DT;
    }
    t.check(
        "nacelles lowered on the ground: proprotor strike",
        s.dead == Some("proprotor strike"),
        format!("{:?}", s.dead),
    );
    t.done();
}

// ------------------------------------------------------------------------------------------------ WASP
struct WA {
    s: Wasp,
    p: Pilot,
    st: State,
}
fn wsea() -> WEnv<'static> {
    WEnv { ground: flat(-800.0), mods: None, rho: Some(1.225) }
}
fn wmk(alt: f64, speed: f64) -> WA {
    let mut s = Wasp::new(9.81);
    s.reset([0.0, alt, 0.0], 0.0, false, None);
    s.body.vel[2] = -speed;
    s.power = 0.55 * WS::P_MAX;
    let mut p = Pilot::new(WASP_PILOT);
    p.reset(0.55);
    WA { s, p, st: State::default() }
}
fn wfly(a: &mut WA, c: Cmd) -> WCtl {
    a.st = state_of(&a.s.body);
    let st = a.st;
    let k = a.p.step(&st, DT, &c);
    WCtl { thr: Some(k.coll), pitch: Some(k.lon), roll: Some(k.lat), yaw: Some(k.ped) }
}
#[derive(Clone, Copy, Debug, Default)]
struct WAvg {
    p: f64,
    pitch: f64,
    vy: f64,
    vf: f64,
    md: f64,
    lip: f64,
    pc: f64,
}
fn wrun(
    a: &mut WA,
    secs: f64,
    mut step: impl FnMut(&mut WA, f64) -> WCtl,
    env: &WEnv,
    last: f64,
    mut each: impl FnMut(&WA, f64, Option<&'static str>),
) -> WAvg {
    let (mut acc, mut n, mut t) = (WAvg::default(), 0.0, 0.0);
    while t < secs {
        let c = step(a, t);
        let e = a.s.step(DT, &c, env);
        each(a, t, e);
        if t > secs - last {
            n += 1.0;
            acc.p += a.s.power;
            acc.pitch += deg(a.st.pitch);
            acc.vy += a.st.vy;
            acc.vf += a.st.vf;
            acc.md += a.s.mom_drag;
            acc.lip += a.s.lip_m;
            acc.pc += a.p.ctl.lon;
        }
        if a.s.dead.is_some() {
            return WAvg::default();
        }
        t += DT;
    }
    for x in [&mut acc.p, &mut acc.pitch, &mut acc.vy, &mut acc.vf, &mut acc.md, &mut acc.lip, &mut acc.pc] {
        *x /= n;
    }
    acc
}
fn wtrim(a: &mut WA, vf: f64, secs: f64) -> WAvg {
    wrun(
        a,
        secs,
        |a, _| wfly(a, Cmd { vx: Some(0.0), vz: Some(-vf), vy: Some(0.0), hdg: Some(0.0), ..Cmd::default() }),
        &wsea(),
        5.0,
        |_, _, _| {},
    )
}

#[test]
fn wasp() {
    let mut t = T::new();
    let g = 9.81;
    let w = WS::MASS * g;
    let a_ = PI * m::pow(WS::R_FAN, 2.0);
    let h = wtrim(&mut wmk(200.0, 0.0), 0.0, 25.0);
    let pid = m::pow(w, 1.5) / (4.0 * WS::SIGMA * 1.225 * a_).sqrt();
    let popen = m::pow(w, 1.5) / (2.0 * 1.225 * a_).sqrt();
    let fm = pid / h.p;
    t.check(
        "hover power vs ideal (wake expanded to the exit)",
        fm > 0.7 && fm < 0.85,
        format!("{:.0} kW, figure of merit {fm:.2}", h.p / 1000.0),
    );
    t.check(
        "the shroud saves power over an open rotor of the same disc",
        h.p < popen / 0.7,
        format!("{:.0} kW vs ~{:.0} kW open", h.p / 1000.0, popen / 0.7 / 1000.0),
    );
    let (ft, fu) = Wasp::flow_for(h.p, 1.225, 0.0);
    let tfan = 0.5 * 1.225 * m::pow(fu / WS::SIGMA, 2.0) * a_;
    t.check(
        "duct lip share of the thrust (from the fan pressure jump)",
        (1.0 - tfan / ft - (1.0 - 1.0 / (2.0 * WS::SIGMA))).abs() < 0.02,
        format!("{:.0}%", 100.0 * (1.0 - tfan / ft)),
    );
    t.check(
        "hover at a sensible power fraction",
        h.p / WS::P_MAX > 0.35 && h.p / WS::P_MAX < 0.75,
        format!("{:.0}%", 100.0 * h.p / WS::P_MAX),
    );
    let rows: Vec<WAvg> = [0.0, 10.0, 20.0, 30.0, 40.0].iter().map(|&v| wtrim(&mut wmk(200.0, v), v, 25.0)).collect();
    let (r10, r20, r40) = (rows[1], rows[2], rows[4]);
    t.check(
        "momentum drag grows with edgewise speed",
        r10.md > 300.0 && r20.md > 1.4 * r10.md,
        format!("{:.0} N at 10 m/s, {:.0} N at 20 m/s", r10.md, r20.md),
    );
    t.check(
        "nose-up lip moment: the vanes trim nose-down",
        r20.lip > 0.0 && r20.pc < rows[0].pc && r40.pc < r20.pc,
        format!("vane {:.2} -> {:.2} -> {:.2}", rows[0].pc, r20.pc, r40.pc),
    );
    t.check(
        "holds 30 m/s level",
        (rows[3].vf - 30.0).abs() < 1.5 && r40.vy.abs() < 0.5,
        format!("{:.1} m/s at {:.0} deg pitch", rows[3].vf, rows[3].pitch),
    );
    // stability and control
    let mut a = wmk(200.0, 10.0);
    wtrim(&mut a, 10.0, 10.0);
    a.s.sas = false;
    let c = WCtl { thr: Some(a.s.thr_cmd), pitch: Some(0.0), roll: Some(0.0), yaw: Some(0.0) };
    let mut max_p = 0.0f64;
    wrun(&mut a, 3.0, |_, _| c, &wsea(), 0.0, |a, _, _| max_p = m::max(max_p, state_of(&a.s.body).pitch.abs()));
    t.check(
        "open loop (stabiliser off, hands off): pitches away",
        max_p > 0.25,
        format!("{:.0} deg within 3 s", deg(max_p)),
    );
    let resp = |md: &dyn Fn(&mut WCtl)| {
        let mut b = wmk(200.0, 0.0);
        wtrim(&mut b, 0.0, 15.0);
        let mut k = WCtl { thr: Some(b.s.thr_cmd), pitch: Some(0.0), roll: Some(0.0), yaw: Some(0.0) };
        md(&mut k);
        wrun(&mut b, 0.6, |_, _| k, &wsea(), 0.0, |_, _, _| {});
        state_of(&b.s.body)
    };
    t.check("pitch vane +: nose up", resp(&|k| k.pitch = Some(0.4)).q > 0.05, String::new());
    t.check("roll vane +: roll right", resp(&|k| k.roll = Some(0.4)).p > 0.05, String::new());
    t.check("fan torque split +: yaw right", resp(&|k| k.yaw = Some(0.5)).r > 0.05, String::new());
    let mut b = wmk(200.0, 40.0);
    let r = wrun(
        &mut b,
        30.0,
        |a, _| wfly(a, Cmd { vx: Some(0.0), vz: Some(-80.0), vy: Some(0.0), hdg: Some(0.0), ..Cmd::default() }),
        &wsea(),
        5.0,
        |_, _, _| {},
    );
    t.check(
        "top speed (full power, 52 deg tilt limit)",
        r.vf > 30.0 && r.vf < 60.0,
        format!("{:.0} m/s at {:.0} deg", r.vf, r.pitch),
    );
    // landing
    let mut a = wmk(15.0, 0.0);
    let env = WEnv { ground: flat(0.0), mods: None, rho: Some(1.225) };
    let mut td: Option<(&str, f64, f64)> = None;
    wrun(
        &mut a,
        25.0,
        |a, _| {
            let vy = -clamp(0.3 + a.s.agl * 0.3, 0.3, 2.0);
            wfly(a, Cmd { vx: Some(0.0), vz: Some(0.0), vy: Some(vy), hdg: Some(0.0), ..Cmd::default() })
        },
        &env,
        0.0,
        |a, tt, e| {
            if let Some(e) = e
                && td.is_none()
            {
                td = Some((e, tt, a.s.body.max_sink));
            }
        },
    );
    t.check("lands on its three feet", td.is_some_and(|x| x.0 == "land" && x.2 < 1.5), format!("{td:?}"));
    t.done();
}

/// rotarycontactbench: crossing the underside of a sky carrier must not launch an aircraft off the map.
#[test]
fn deep_contact() {
    let mut checks = 0;
    for dt in [1.0 / 60.0, 1.0 / 30.0, 0.1] {
        for depth in [3.0, 20.0, 70.0] {
            let gy = move |_: f64, _: f64| 60.0 + depth;
            let ground = || Ground { ground_y: &gy, water: Some(&|_, _| false), surf_vel: None };
            let finite = |p: [f64; 3], v: [f64; 3]| p.iter().chain(v.iter()).all(|x| x.is_finite());
            // CH-46
            let mut s = Ch46::new(9.81);
            s.reset([0.0, 60.0, 0.0], 0.0, false, None);
            let env = ch46::Env { ground: ground(), mods: None, rho: None, floats: false };
            let mut peak = 0.0f64;
            for _ in 0..30 {
                if s.dead.is_some() {
                    break;
                }
                s.step(dt, &ch46::Ctl { coll: Some(0.5), ..ch46::Ctl::default() }, &env);
                peak = m::max(peak, m::hypot3(s.body.vel[0], s.body.vel[1], s.body.vel[2]));
                assert!(finite(s.body.pos, s.body.vel), "CH-46 remains finite");
            }
            assert!(s.dead.is_some(), "CH-46 reports a collision");
            assert!(peak < 20.0, "CH-46 contact is bounded: {peak}");
            checks += 1;
            // MV-22
            let mut s = Mv22::new(9.81);
            s.reset([0.0, 60.0, 0.0], 0.0, false, None, 90.0);
            let env = MEnv { ground: ground(), mods: None, rho: None, floats: false };
            let mut peak = 0.0f64;
            for _ in 0..30 {
                if s.dead.is_some() {
                    break;
                }
                s.step(dt, &MCtl { tcl: Some(0.5), nac: Some(90.0), ..MCtl::default() }, &env);
                peak = m::max(peak, m::hypot3(s.body.vel[0], s.body.vel[1], s.body.vel[2]));
                assert!(finite(s.body.pos, s.body.vel), "MV-22 remains finite");
            }
            assert!(s.dead.is_some(), "MV-22 reports a collision");
            assert!(peak < 20.0, "MV-22 contact is bounded: {peak}");
            checks += 1;
            // WASP
            let mut s = Wasp::new(9.81);
            s.reset([0.0, 60.0, 0.0], 0.0, false, None);
            let env = WEnv { ground: ground(), mods: None, rho: None };
            let mut peak = 0.0f64;
            for _ in 0..30 {
                if s.dead.is_some() {
                    break;
                }
                s.step(dt, &WCtl { thr: Some(0.5), ..WCtl::default() }, &env);
                peak = m::max(peak, m::hypot3(s.body.vel[0], s.body.vel[1], s.body.vel[2]));
                assert!(finite(s.body.pos, s.body.vel), "WASP remains finite");
            }
            assert!(s.dead.is_some(), "WASP reports a collision");
            assert!(peak < 20.0, "WASP contact is bounded: {peak}");
            checks += 1;
        }
    }
    println!("{checks}/{checks} deep-contact cases pass (3 aircraft, 3 frame rates, 3 deck depths)");
}
