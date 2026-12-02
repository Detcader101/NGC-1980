//! The UH-1H's edge cases (heli-edge1). Starts trimmed by the validation bench's autopilot (tests/hueypilot, the port
//! of tools/hueypilot.mjs) at the case's own frame rate; then the script. Axes:
//! - `ap` 1: the bench autopilot flies (holds `spd` kt, heading `hdg` deg, height, or `vs` fpm); 0: open loop
//! - `sas` 1: the stability assist (heli.rs `assist` / `assist_tuned`) between the stick and the rotor
//! - `cx`, `cy`, `pedal`, `coll`, `throttle`: absolute stick, pedal, lever, grip (with `sas`, the stick the pilot
//!   holds: hands-off 0); `dcx`, `dcy`, `dped`, `dcoll`: added to the trim (steps "of 10 % cyclic")
//! - `rpmhold` r: the collective holds the rotor at r (fraction of 324 rpm), as the validation bench's autorotation
//! - `hold` 1: the airframe is held (position, attitude, velocity, rates) while rotor and engine run
//!
//! Options: `port` (the exact port: heli.js / hueyfm.js), `native` (the program's flight model today:
//! `Tune::native`, fm-audit), and the named cures on top of `native`.
use crate::form::{Case, Probe, Read, Script, Target, Tk, Trace};
use crate::hueypilot::{self as hp, Pilot};
use ngc_air::heli::{AssistI, AssistTune, HeliCtl, assist_tuned};
use ngc_air::huey::{Air, Ctl, Env, HoverDamping, HueySim, Tune, uh1h as U};
use ngc_core::three::Vector3;

const KT: f64 = 1.0 / 1.94384;
const LB: f64 = 2.20462;
const FT: f64 = 0.3048;
const FPM: f64 = 196.85;
const DEG: f64 = 180.0 / std::f64::consts::PI;

/// Where a case starts.
#[derive(Clone, Copy, Debug)]
pub enum Start {
    /// level flight at `kt` (true, = indicated at sea level), `alt` m over the sea, gross weight `gw` lb
    Level { kt: f64, alt: f64, gw: f64 },
    /// hover with the skids `skid_ft` above flat dry ground (`alt` ignored), or out of ground effect over the sea at
    /// `alt` m when `skid_ft` is NaN
    Hover { skid_ft: f64, alt: f64, gw: f64 },
    /// not flown: the stability derivatives about a trim at `kt` (Heffley's mass, 3629 kg), on a held airframe with
    /// the stabilizer bar held (the validation bench's method): channels Lp, Mq, Nr, Zw (1/s)
    Deriv { kt: f64 },
}

/// The option sets: (flight model, assist).
pub fn option(name: &str) -> (Tune, AssistTune) {
    let native = Tune::native(Air::isa(0.0, 15.0));
    match name {
        "port" => (Tune::source(), AssistTune::SOURCE),
        "native" => (native, AssistTune::SOURCE),
        "+assist" => (native, atune()),
        "port+assist" => (Tune::source(), atune()),
        "+auto" => (env_over("AUTO", native.autorotation_fit()), AssistTune::SOURCE),
        "+rec" => (native.autorotation_fit(), AssistTune::NATIVE),
        "+rbs" => (Tune { ret_lam: -1.0, ..native }, AssistTune::SOURCE),
        "+dampE" => (env_over("DAMP", native.hover_damping(HoverDamping::Edge)), AssistTune::SOURCE),
        "+dampH" => (env_over("DAMP", native.hover_damping(HoverDamping::Heffley)), AssistTune::SOURCE),
        o => panic!("no option {o}"),
    }
}

fn envs(start: &Start) -> Env<'static> {
    match start {
        Start::Hover { skid_ft, .. } if skid_ft.is_finite() => hp::land(),
        _ => hp::sea(),
    }
}

/// Body velocity (FRD).
fn body_vel(h: &HueySim) -> Vector3 {
    ngc_air::to_f(h.vel.apply_quaternion(h.q.invert()))
}
fn wrap(a: f64) -> f64 {
    let mut a = a % 360.0;
    if a > 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

pub const CHANNELS: [&str; 35] = [
    "kias", "gs", "beta", "hdg", "trk", "htd", "trate", "roll", "pitch", "p", "q", "r", "alt", "agl", "vz", "rpm",
    "torque", "coll", "cx", "cy", "ped", "stall", "vrs", "u", "rod", "gr", "p_ind", "p_prof", "p_lc", "p_fx", "p_fz",
    "p_tail", "p_h", "x", "z",
];

pub fn run(case: &Case<Start>, opt: &str, rate: f64) -> Trace {
    let (tune, at) = option(opt);
    if let Start::Deriv { kt } = case.start {
        return derivs(tune, kt, rate);
    }
    let dt = 1.0 / rate;
    let sc = Script::parse(case.script);
    let env = envs(&case.start);
    // ---- the start: trimmed by the bench autopilot for 30 s at this rate
    let (kt, y, gw) = match case.start {
        Start::Level { kt, alt, gw } => (kt, alt, gw),
        Start::Hover { skid_ft, alt, gw } => {
            (0.0, if skid_ft.is_finite() { U::SKID_Z + skid_ft * FT } else { alt }, gw)
        }
        Start::Deriv { .. } => unreachable!(),
    };
    let mut h = HueySim::new(hp::G);
    h.tune = tune;
    h.reset(Vector3::new(0.0, y, 0.0), 0.0, false, 1.0);
    h.vel = Vector3::new(0.0, 0.0, -kt * KT);
    h.fuel_kg = gw / LB - U::MASS_OP;
    h.c.coll = 0.42;
    let mut p: Pilot = hp::pilot(hp::PO { v: kt * KT, ..Default::default() });
    let beep0 = sc.get("beep", 0.0, 0.0).unwrap_or(0.0);
    p.ctl.beep = beep0;
    let mut c = p.ctl;
    let mut t = 0.0;
    while t < 30.0 {
        p.vz = hp::clamp((y - h.pos.y) * 0.5, -2.0, 2.0);
        c = p.step(&h, dt);
        h.step(dt, &c, &env);
        t += dt;
    }
    let trim = c;
    // the assist warm-started on the trim (its integrators hold the trimmed stick, its attitude targets the trimmed one)
    let (pitch0, aroll0, _) = h.attitude();
    let mut ai = AssistI {
        lon: trim.cy,
        lat: trim.cx,
        ped: trim.pedal,
        th: hp::clamp(pitch0, -0.1, 0.2),
        ph: hp::clamp(-aroll0, -0.05, 0.05),
    };
    let y0 = h.pos.y;
    let (hdg0, trk0) = (h.heading(), h.heading());
    let (mut hdg_u, mut trk_u) = (0.0, 0.0);
    let (mut hdg_p, mut trk_p) = (hdg0, trk0);
    let mut ic = trim.coll;
    let mut tr = Trace::new(&CHANNELS);
    // ---- the script
    let mut t = 0.0;
    while t < case.secs + 1e-9 {
        let g = |a: &str, d: f64| sc.get(a, t, d);
        let ap = g("ap", 0.0).unwrap_or(0.0) > 0.5;
        let sas = g("sas", 0.0).unwrap_or(0.0) > 0.5;
        let mut ctl: Ctl;
        if ap {
            if let Some(v) = g("spd", kt) {
                p.v = v * KT;
            }
            if let Some(hd) = g("hdg", 0.0) {
                p.hdg = hd / DEG;
            }
            p.vz = match g("vs", 0.0) {
                Some(v) => v / FPM,
                None => hp::clamp((g("alt", y0).unwrap_or(y0) - h.pos.y) * 0.5, -2.0, 2.0),
            };
            ctl = p.step(&h, dt);
        } else {
            ctl = trim;
            if sas {
                ctl.cx = 0.0;
                ctl.cy = 0.0;
                ctl.pedal = 0.0;
            }
        }
        if let Some(v) = g("cx", 0.0) {
            ctl.cx = v;
        }
        if let Some(v) = g("cy", 0.0) {
            ctl.cy = v;
        }
        if let Some(v) = g("pedal", 0.0) {
            ctl.pedal = v;
        }
        if let Some(v) = g("coll", trim.coll) {
            ctl.coll = v;
        }
        ctl.cx += g("dcx", 0.0).unwrap_or(0.0);
        ctl.cy += g("dcy", 0.0).unwrap_or(0.0);
        ctl.pedal += g("dped", 0.0).unwrap_or(0.0);
        ctl.coll += g("dcoll", 0.0).unwrap_or(0.0);
        if let Some(v) = g("throttle", 1.0) {
            ctl.throttle = v;
        }
        ctl.beep = g("beep", 0.0).unwrap_or(beep0);
        if let Some(r) = g("rpmhold", 1.0)
            && r > 0.0
        {
            ic = hp::clamp(ic + (h.rpm() - r) * 1.5 * dt, 0.0, 1.0);
            ctl.coll = hp::clamp(ic + (h.rpm() - r) * 2.0, 0.0, 1.0);
        }
        if sas {
            let mut hc = HeliCtl {
                cx: ctl.cx,
                cy: ctl.cy,
                pedal: ctl.pedal,
                coll: ctl.coll,
                sas: true,
                fire: false,
                winch: false,
                rocket: false,
                bomb: false,
                hat_x: 0.0,
                hat_y: 0.0,
                source: String::new(),
                raw: (ctl.cx, ctl.cy, ctl.pedal),
                starter: None,
                press: None,
            };
            assist_tuned(&mut hc, &h, dt, &mut ai, None, &at);
            ctl.cx = hc.cx;
            ctl.cy = hc.cy;
            ctl.pedal = hc.pedal;
        }
        let held = g("hold", 0.0).unwrap_or(0.0) > 0.5;
        let saved = (h.pos, h.vel, h.q, h.w);
        h.step(dt, &ctl, &env);
        if held {
            (h.pos, h.vel, h.q, h.w) = saved;
        }
        t += dt;
        for e in &h.events {
            tr.events.push((t, e.e.as_str()));
        }
        // ---- read-outs
        let vb = body_vel(&h);
        let pw = power_budget(&h, vb);
        let (pitch, aroll, _) = h.attitude();
        let hdg = h.heading();
        let gs = (h.vel.x * h.vel.x + h.vel.z * h.vel.z).sqrt();
        let trk = if gs > 0.5 { h.vel.x.atan2(-h.vel.z) } else { trk_p };
        hdg_u += wrap((hdg - hdg_p) * DEG);
        trk_u += wrap((trk - trk_p) * DEG);
        let trate = wrap((trk - trk_p) * DEG) / dt;
        hdg_p = hdg;
        trk_p = trk;
        let mut f = h.forward();
        f.y = 0.0;
        let f = f.normalize();
        let u = h.vel.dot(f);
        tr.push(
            t,
            vec![
                h.ias,
                gs / KT,
                vb.y.atan2(vb.x.max(1.0)) * DEG,
                hdg_u,
                trk_u,
                if gs > 0.5 { wrap(hdg_u - trk_u) } else { 0.0 },
                trate,
                -aroll * DEG,
                pitch * DEG,
                -h.w.z * DEG,
                h.w.x * DEG,
                -h.w.y * DEG,
                h.pos.y,
                h.agl,
                h.vel.y * FPM,
                h.rpm() * 100.0,
                h.torque,
                ctl.coll,
                ctl.cx,
                ctl.cy,
                ctl.pedal,
                h.stall,
                h.vrs,
                u / KT,
                -h.vel.y * FPM,
                if h.vel.y < -0.1 { gs / -h.vel.y } else { 0.0 },
                pw[0],
                pw[1],
                pw[2],
                pw[3],
                pw[4],
                pw[5],
                pw[6],
                h.pos.x,
                h.pos.z,
            ],
        );
        if let Some(d) = h.dead {
            tr.end = Some(d.as_str());
            break;
        }
    }
    tr
}

const fn goal(k: Tk, source: &'static str) -> Target {
    Target { k, source, published: false }
}
const fn publ(k: Tk, source: &'static str) -> Target {
    Target { k, source, published: true }
}
const INFO: Target = Target { k: Tk::Info, source: "", published: false };
const fn rd(label: &'static str, what: &'static str, unit: &'static str, probe: Probe, target: Target) -> Read {
    Read { label, what, unit, probe, target }
}

pub fn cases() -> Vec<Case<Start>> {
    let mut v = Vec::new();
    let ball = "QUALITY.md Q2 (ball centred)";
    // ------------------------------------------------------------------ the assist's slip term (goal 2)
    for (kt, id_t, id_h, id_b) in [
        (60.0, "slip.turn.60", "slip.hold.60", "slip.bank.60"),
        (80.0, "slip.turn.80", "slip.hold.80", "slip.bank.80"),
        (100.0, "slip.turn.100", "slip.hold.100", "slip.bank.100"),
    ] {
        let opts = vec!["port", "native", "+assist", "port+assist"];
        v.push(Case {
            id: id_t,
            what: "assist on, stick right 0.5 (16 deg bank) from 1 s, pedals and collective untouched",
            start: Start::Level { kt, alt: 300.0, gw: 8000.0 },
            script: "0:sas=1 1:cx=0.5",
            secs: 14.0,
            options: opts.clone(),
            reads: vec![
                rd(
                    "beta",
                    "steady sideslip |beta|, 9-13 s",
                    "deg",
                    Probe::MeanAbs("beta", 9.0, 13.0),
                    goal(Tk::AtMost(2.0), ball),
                ),
                rd(
                    "htd",
                    "heading - track 12 s after the stick",
                    "deg",
                    Probe::At("htd", 13.0),
                    goal(Tk::Within(0.0, 3.0), ball),
                ),
                rd("betamax", "largest |beta| in the turn", "deg", Probe::MaxAbs("beta", 1.0, 14.0), INFO),
                rd("bank", "bank, 9-13 s", "deg", Probe::Mean("roll", 9.0, 13.0), INFO),
                rd("trate", "turn rate (track), 9-13 s", "deg/s", Probe::Mean("trate", 9.0, 13.0), INFO),
            ],
        });
        v.push(Case {
            id: id_h,
            what: "assist on, right pedal 0.5 held 1-9 s, then released",
            start: Start::Level { kt, alt: 300.0, gw: 8000.0 },
            script: "0:sas=1 1:pedal=0.5 9:pedal=0",
            secs: 17.0,
            options: opts.clone(),
            reads: vec![
                rd("held", "sideslip with the pedal held, 6-9 s", "deg", Probe::Mean("beta", 6.0, 9.0), INFO),
                rd("drift", "largest |beta| while held", "deg", Probe::MaxAbs("beta", 1.0, 9.0), INFO),
                rd(
                    "after",
                    "|beta| 4-8 s after release",
                    "deg",
                    Probe::MeanAbs("beta", 13.0, 17.0),
                    goal(Tk::AtMost(2.0), ball),
                ),
            ],
        });
        v.push(Case {
            id: id_b,
            what: "assist on, full right stick 1-4 s (31 deg bank), then hands-off",
            start: Start::Level { kt, alt: 300.0, gw: 8000.0 },
            script: "0:sas=1 1:cx=1 4:cx=0",
            secs: 16.0,
            options: opts,
            reads: vec![
                rd(
                    "roll-in",
                    "largest |beta| rolling in and in the bank, 1-4 s",
                    "deg",
                    Probe::MaxAbs("beta", 1.0, 4.0),
                    INFO,
                ),
                rd(
                    "after",
                    "|beta| after the roll-out, 10-16 s",
                    "deg",
                    Probe::MeanAbs("beta", 10.0, 16.0),
                    goal(Tk::AtMost(2.0), ball),
                ),
                rd("htd", "heading - track at 16 s", "deg", Probe::At("htd", 16.0), goal(Tk::Within(0.0, 3.0), ball)),
            ],
        });
    }
    // ------------------------------------------------------------------ hover damping against Heffley (goal 4)
    let heff = "Heffley NASA CR-3144 Tab V-3";
    for (kt, id, lp, mq, nr) in
        [(0.0, "deriv.h", -0.572, -0.190, -0.7094), (60.0, "deriv.60", -1.1266, -0.523, -1.2827)]
    {
        v.push(Case {
            id,
            what: "stability derivatives, held airframe, bar held (8000 lb, sea level)",
            start: Start::Deriv { kt },
            script: "",
            secs: 0.0,
            options: vec!["port", "native", "+dampE", "+dampH"],
            reads: vec![
                rd("Lp", "roll damping L'p", "1/s", Probe::At("Lp", 1.0), publ(Tk::WithinRel(lp, 0.3), heff)),
                rd("Mq", "pitch damping Mq", "1/s", Probe::At("Mq", 1.0), publ(Tk::WithinRel(mq, 0.3), heff)),
                rd("Nr", "yaw damping N'r", "1/s", Probe::At("Nr", 1.0), publ(Tk::WithinRel(nr, 0.3), heff)),
            ],
        });
    }
    // ------------------------------------------------------------------ the hover in the hands (goal 4)
    let oge = Start::Hover { skid_ft: f64::NAN, alt: 300.0, gw: 8000.0 };
    let dopts = || vec!["port", "native", "+dampE", "+dampH"];
    v.push(Case {
        id: "resp.roll",
        what: "hover OGE, assist off: lateral cyclic step +0.1 (1.65 cm) at 1 s",
        start: oge,
        script: "1:dcx=0.1",
        secs: 4.0,
        options: dopts(),
        reads: vec![
            rd("tau", "time to 63 % of the 3-s peak roll rate", "s", Probe::Rise("p", 0.632, 1.0), INFO),
            rd("p1", "roll rate 1 s after the step", "deg/s", Probe::At("p", 2.0), INFO),
            rd("pmax", "peak roll rate, 3 s", "deg/s", Probe::MaxAbs("p", 1.0, 4.0), INFO),
        ],
    });
    v.push(Case {
        id: "resp.pitch",
        what: "hover OGE, assist off: longitudinal cyclic step 0.1 forward at 1 s",
        start: oge,
        script: "1:dcy=-0.1",
        secs: 4.0,
        options: dopts(),
        reads: vec![
            rd("q1", "pitch rate 1 s after the step", "deg/s", Probe::At("q", 2.0), INFO),
            rd("qmax", "peak pitch rate, 3 s", "deg/s", Probe::MaxAbs("q", 1.0, 4.0), INFO),
        ],
    });
    v.push(Case {
        id: "resp.yaw",
        what: "hover OGE, assist off: pedal step +0.1 (right) at 1 s",
        start: oge,
        script: "1:dped=0.1",
        secs: 5.0,
        options: dopts(),
        reads: vec![
            rd("tau", "time to 63 % of the 4-s peak yaw rate", "s", Probe::Rise("r", 0.632, 1.0), INFO),
            rd("r2", "yaw rate 2 s after the step", "deg/s", Probe::At("r", 3.0), INFO),
        ],
    });
    v.push(Case {
        id: "hover.settle",
        what: "hover OGE, assist on: stick right 0.6 for 0.5 s at 1 s, then hands-off",
        start: oge,
        script: "0:sas=1 1:cx=0.6 1.5:cx=0",
        secs: 16.0,
        options: dopts(),
        reads: vec![
            rd("roll", "time for the bank to stay within 1 deg", "s", Probe::Settle("roll", 1.0, 1.5), INFO),
            rd("rollmax", "largest bank", "deg", Probe::MaxAbs("roll", 1.0, 16.0), INFO),
            rd("drift", "time for the ground speed to stay within 0.5 kt", "s", Probe::Settle("gs", 0.5, 1.5), INFO),
        ],
    });
    v.push(Case {
        id: "hover.pedal",
        what: "hover OGE, assist on: right pedal 0.6 for 1 s at 1 s, then released",
        start: oge,
        script: "0:sas=1 1:pedal=0.6 2:pedal=0",
        secs: 10.0,
        options: dopts(),
        reads: vec![
            rd("turn", "heading change", "deg", Probe::At("hdg", 10.0), INFO),
            rd("settle", "time for the yaw rate to stay within 1 deg/s", "s", Probe::Settle("r", 1.0, 2.0), INFO),
        ],
    });
    // ------------------------------------------------------------------ the edges of the envelope (goal 5)
    let eopts = || vec!["port", "native", "+rec"];
    let faa = "FAA-H-8083-21 ch 11";
    v.push(Case {
        id: "vrs.entry",
        what: "hover OGE 600 m, collective lowered 0.12 at 1 s and held, no speed",
        start: Start::Hover { skid_ft: f64::NAN, alt: 600.0, gw: 8000.0 },
        script: "1:dcoll=-0.12",
        secs: 20.0,
        options: eopts(),
        reads: vec![
            rd("vrsmax", "largest ring-state level (0..1)", "", Probe::Max("vrs", 1.0, 20.0), INFO),
            rd(
                "rod",
                "rate of descent when the ring state reaches 0.3",
                "fpm",
                Probe::AtFirstAbove("rod", "vrs", 0.3),
                goal(Tk::AtLeast(300.0), "FAA-H-8083-21 ch 11 (>= 300 fpm, below ETL)"),
            ),
            rd("rodmax", "largest rate of descent", "fpm", Probe::Max("rod", 1.0, 20.0), INFO),
        ],
    });
    v.push(Case {
        id: "vrs.recover",
        what: "as vrs.entry; at 8 s cyclic 0.3 forward and the collective back to the trim",
        start: Start::Hover { skid_ft: f64::NAN, alt: 600.0, gw: 8000.0 },
        script: "1:dcoll=-0.12 8:dcoll=0 8:dcy=-0.3",
        secs: 25.0,
        options: eopts(),
        reads: vec![
            rd(
                "out",
                "time from 8 s until the ring state is below 0.05",
                "s",
                Probe::FirstBelow("vrs", 0.05, 8.0),
                INFO,
            ),
            rd("lost", "lowest height (from 600 m)", "m", Probe::Min("alt", 0.0, 25.0), INFO),
        ],
    });
    v.push(Case {
        id: "rbs",
        what: "level flight from 100 kt, the bench autopilot asked for 150 kt over 40 s, holding height",
        start: Start::Level { kt: 100.0, alt: 600.0, gw: 8000.0 },
        script: "0:ap=1 2:spd=150~40",
        secs: 45.0,
        options: vec!["port", "native", "+rec", "+rbs"],
        reads: vec![
            rd(
                "onset",
                "airspeed when the retreating-blade stall reaches 0.1",
                "kt",
                Probe::AtFirstAbove("kias", "stall", 0.1),
                INFO,
            ),
            rd("vmax", "highest airspeed reached", "kt", Probe::Max("kias", 0.0, 45.0), INFO),
            rd(
                "q",
                "pitch rate at the onset (+ up)",
                "deg/s",
                Probe::AtFirstAbove("q", "stall", 0.1),
                goal(Tk::AtLeast(0.0), faa),
            ),
            rd(
                "p",
                "roll rate at the onset (+ right; the retreating side is left)",
                "deg/s",
                Probe::AtFirstAbove("p", "stall", 0.1),
                goal(Tk::AtMost(0.0), faa),
            ),
        ],
    });
    let rpm_lim = "TM Fig 9-2.1 rpm lines (294-339 power off)";
    v.push(Case {
        id: "eng.cruise",
        what: "90 kt level, throttle cut at 1 s; 1 s later the collective down to hold 314 rpm, 80 kt held",
        start: Start::Level { kt: 90.0, alt: 600.0, gw: 8000.0 },
        script: "0:ap=1 1:throttle=0 2:rpmhold=0.96914 2:spd=80",
        secs: 30.0,
        options: eopts(),
        reads: vec![
            rd("rpmmin", "lowest rotor rpm", "%", Probe::Min("rpm", 1.0, 30.0), goal(Tk::AtLeast(90.74), rpm_lim)),
            rd(
                "rod",
                "rate of descent, 20-30 s",
                "fpm",
                Probe::Mean("rod", 20.0, 30.0),
                publ(Tk::WithinRel(1786.0, 0.1), "TM Fig 9-2.1 (80 kt)"),
            ),
        ],
    });
    v.push(Case {
        id: "eng.lowrotor",
        what: "hover OGE, throttle cut at 1 s, collective not lowered",
        start: Start::Hover { skid_ft: f64::NAN, alt: 600.0, gw: 8000.0 },
        script: "1:throttle=0",
        secs: 8.0,
        options: eopts(),
        reads: vec![
            rd("horn", "time to the low-rpm warning (92.6 %)", "s", Probe::FirstBelow("rpm", 92.6, 1.0), INFO),
            rd("limit", "time to 294 rpm (90.7 %)", "s", Probe::FirstBelow("rpm", 90.74, 1.0), INFO),
            rd("rpm5", "rotor rpm 5 s after the cut", "%", Probe::At("rpm", 6.0), INFO),
        ],
    });
    v.push(Case {
        id: "eng.hover",
        what: "hover 3 ft over flat ground, throttle cut at 1 s, the collective held",
        start: Start::Hover { skid_ft: 3.0, alt: 0.0, gw: 8000.0 },
        script: "1:throttle=0",
        secs: 8.0,
        options: eopts(),
        reads: vec![
            rd("sink", "largest sink rate before the skids settle", "fpm", Probe::Min("vz", 1.0, 8.0), INFO),
            rd("hard", "time of a hard landing (none: -)", "s", Probe::Event("hardland"), INFO),
            rd("crash", "time of a crash (none: -)", "s", Probe::Event("crash"), INFO),
        ],
    });
    for (dc, id) in [(-0.06, "land.sink1"), (-0.10, "land.sink2"), (-0.16, "land.sink3")] {
        let script: &'static str = match id {
            "land.sink1" => "1:dcoll=-0.06",
            "land.sink2" => "1:dcoll=-0.10",
            _ => "1:dcoll=-0.16",
        };
        let _ = dc;
        v.push(Case {
            id,
            what: "hover 30 ft over flat ground, collective lowered at 1 s and held to the ground",
            start: Start::Hover { skid_ft: 30.0, alt: 0.0, gw: 8000.0 },
            script,
            secs: 10.0,
            options: eopts(),
            reads: vec![
                rd("sink", "largest sink rate", "fpm", Probe::Min("vz", 1.0, 10.0), INFO),
                rd("hard", "time of a hard landing (model: sink > 886 fpm)", "s", Probe::Event("hardland"), INFO),
                rd("crash", "time of a crash (model: sink > 1575 fpm)", "s", Probe::Event("crash"), INFO),
            ],
        });
    }
    v.push(Case {
        id: "fri.circuit",
        what: "80 kt, assist on: stick right 0.5 2-10 s, back 0.3 12-16 s, left 0.5 18-26 s (frame-rate independence)",
        start: Start::Level { kt: 80.0, alt: 300.0, gw: 8000.0 },
        script: "0:sas=1 2:cx=0.5 10:cx=0 12:cy=0.3 16:cy=0 18:cx=-0.5 26:cx=0",
        secs: 40.0,
        options: vec!["port", "+rec"],
        reads: vec![
            rd("x", "east at 40 s", "m", Probe::At("x", 40.0), INFO),
            rd("z", "south at 40 s", "m", Probe::At("z", 40.0), INFO),
            rd("alt", "height at 40 s", "m", Probe::At("alt", 40.0), INFO),
            rd("hdg", "heading change at 40 s", "deg", Probe::At("hdg", 40.0), INFO),
        ],
    });
    // ------------------------------------------------------------------ level flight (validate's rows, flown at the three rates)
    for (kt, psi, id) in [(60.0, 19.9, "level.60"), (90.0, 25.5, "level.90"), (100.0, 29.7, "level.100")] {
        v.push(Case {
            id,
            what: "level flight, 8000 lb, sea level, 314 rotor rpm, the bench autopilot",
            start: Start::Level { kt, alt: 300.0, gw: 8000.0 },
            script: "0:ap=1 0:beep=-0.03086",
            secs: 15.0,
            options: vec!["port", "native", "+auto"],
            reads: vec![rd(
                "torque",
                "torque, 5-15 s",
                "psi",
                Probe::Mean("torque", 5.0, 15.0),
                publ(Tk::WithinRel(psi, 0.07), "TM Fig 7-6 sh 13 (read, fm-audit)"),
            )],
        });
    }
    // ------------------------------------------------------------------ autorotation against TM Fig 9-2.1 (goal 3)
    let fig = "TM 55-1520-210-10 Fig 9-2.1 (read)";
    for (kt, rod, id) in [
        (50.0, 1625.0, "auto.50"),
        (59.0, 1600.0, "auto.59"),
        (70.0, 1652.0, "auto.70"),
        (80.0, 1786.0, "auto.80"),
        (94.0, 2062.0, "auto.94"),
        (100.0, 2204.0, "auto.100"),
    ] {
        let mut reads = vec![rd(
            "rod",
            "rate of descent, 25-35 s",
            "fpm",
            Probe::Mean("rod", 25.0, 35.0),
            publ(Tk::WithinRel(rod, 0.10), fig),
        )];
        if kt == 94.0 {
            reads.push(rd(
                "glide",
                "glide ratio at the best-glide speed, 25-35 s",
                ":1",
                Probe::Mean("gr", 25.0, 35.0),
                publ(Tk::Within(4.5, 0.2), "TM Fig 9-2.1 (example 4.5; the curve 4.7)"),
            ));
        } else {
            reads.push(rd("glide", "glide ratio, 25-35 s", ":1", Probe::Mean("gr", 25.0, 35.0), INFO));
        }
        reads.push(rd("rpm", "rotor rpm held, %", "%", Probe::Mean("rpm", 25.0, 35.0), INFO));
        v.push(Case {
            id,
            what: "throttle off, the collective holding 314 rotor rpm, the bench autopilot holding the speed",
            start: Start::Level { kt, alt: 600.0, gw: 8000.0 },
            script: "0:ap=1 0:throttle=0 0:rpmhold=0.96914",
            secs: 35.0,
            options: vec!["port", "native", "+auto"],
            reads,
        });
    }
    v
}

/// AssistTune::NATIVE, or `ATUNE=slip_p,slip_i,turn` from the environment (the gains' sweep in the findings).
fn atune() -> AssistTune {
    match std::env::var("ATUNE") {
        Ok(s) => {
            let v: Vec<f64> = s.split(',').map(|x| x.parse().unwrap()).collect();
            AssistTune { slip_p: v[0], slip_i: v[1], turn: v[2] }
        }
        Err(_) => AssistTune::NATIVE,
    }
}

/// Overrides of the tune's fields from the environment variable `var` (`k=v,...`: the sweeps in the findings).
fn env_over(var: &str, mut t: Tune) -> Tune {
    if let Ok(s) = std::env::var(var) {
        for kv in s.split(',') {
            let (k, v) = kv.split_once('=').unwrap();
            let v: f64 = v.parse().unwrap();
            match k {
                "d1" => t.d1 = v,
                "d3" => t.d3_fwd = v,
                "mk" => t.mach_k = v,
                "mdd" => t.mach_dd = v,
                "ind" => t.ind_k = v,
                "prof" => t.prof_mu = v,
                "hcd" => t.h_cd = v,
                "acc" => t.acc_q = v,
                "fp" => t.flap_p = v,
                "fq" => t.flap_q = v,
                "rd" => t.roll_damp = v,
                "yd" => t.yaw_damp = v,
                "yb" => t.yaw_base = v,
                _ => panic!("{var}: no field {k}"),
            }
        }
    }
    t
}

/// The power budget (kW) at the sim's state, from its own formulas (huey.rs main_rotor and sub; the mu, ct, li, lc it
/// stored on its last substep): the main rotor's induced, profile (with the tip Mach and stall terms) and climb terms (`ct * ind_k * li`,
/// `sigma cd / 8 (1 + prof_mu mu^2)`, `ct * lc`, each times rho A Vt^3), the fuselage's drag power along its x and z
/// axes (Talbot's D1 / L1 and D3 / L1 terms with the rotor wake), the tail rotor's and the H-force's. A diagnostic for
/// the autorotation fit; not used by any target.
fn power_budget(h: &HueySim, vb: Vector3) -> [f64; 7] {
    let t = &h.tune;
    let om = h.omega.max(0.5);
    let vt = om * U::R;
    let area = std::f64::consts::PI * U::R * U::R;
    let k = t.air.rho * area * vt * vt * vt / 1000.0;
    let ct = h.ct;
    let cdm = 6.0 * ct.abs() / (U::SIGMA * U::A);
    let us = vb.x * U::SHAFT_TILT.cos() + vb.z * U::SHAFT_TILT.sin();
    let tip = ((vt + us.abs()) / t.air.sound - t.mach_dd).max(0.0);
    let cd = U::CD0 - 0.0216 * cdm + 0.4 * cdm * cdm + t.mach_k * tip * tip + 0.02 * h.stall;
    let lc = h.lc.unwrap_or(0.0);
    let mu = h.mu;
    let (u, vv) = (vb.x, vb.y);
    let vi = h.li.max(0.0) * h.omega.max(1.0) * U::R;
    let sst = |a: f64, b: f64, x: f64| {
        let s = ((x - a) / (b - a)).clamp(0.0, 1.0);
        s * s * (3.0 - 2.0 * s)
    };
    let wake = 1.0 - sst(4.0, 18.0, u.hypot(vv));
    let w = vb.z - 0.9 * vi * wake;
    let au = u.abs();
    use U::fus as F;
    let fs = if t.airframe_sigma { t.air.sigma() } else { 1.0 };
    let d3 = F::D3 * (if t.d3_fwd == 1.0 { 1.0 } else { wake + (1.0 - wake) * t.d3_fwd });
    let l1t = if au > 3.0 { F::L1 * w * w / au } else { 0.0 };
    let fx = u * (-t.d1 * au + l1t) * fs;
    let fz = w * (-d3 * w.abs() - F::L1 * au) * fs;
    let vtm = h.omega.max(1.0) * U::R;
    let hf = (U::SIGMA * t.h_cd / 4.0) * mu * t.air.rho * area * vtm * vtm;
    [
        ct * t.ind_k * h.li * k,
        U::SIGMA * cd / 8.0 * (1.0 + t.prof_mu * mu * mu) * k,
        ct * lc * k,
        -fx * u / 1000.0,
        -fz * vb.z / 1000.0,
        h.q_tail * h.omega / 1000.0,
        hf * (u * u + vv * vv).sqrt() / 1000.0,
    ]
}

/// Hold the airframe (position, attitude, velocity, rates, stabilizer bar) while rotor, inflow and engine settle.
fn hold(h: &mut HueySim, c: &Ctl, env: &Env, secs: f64) {
    let dt = 1.0 / 240.0;
    let mut t = 0.0;
    while t < secs {
        let s = (h.pos, h.vel, h.q, h.w, h.bx, h.by);
        h.step(dt, c, env);
        (h.pos, h.vel, h.q, h.w, h.bx, h.by) = s;
        t += dt;
    }
}
/// The derivatives (the validation bench's `deriv`, examples/validate/uh1h.rs): trimmed by the bench autopilot at
/// `kt` at the case's rate, then central differences of one 1/240 s substep's body acceleration about the held state
/// (p, q, r perturbed by 0.05 rad/s, w by 0.5 m/s, each side settled 0.6 s). A one-sample trace.
fn derivs(tune: Tune, kt: f64, rate: f64) -> Trace {
    let dt = 1.0 / rate;
    let env = hp::sea();
    let mut h = HueySim::new(hp::G);
    h.tune = tune;
    h.reset(Vector3::new(0.0, 0.0, 0.0), 0.0, false, 1.0);
    h.vel = Vector3::new(0.0, 0.0, -kt * KT);
    h.fuel_kg = 8000.0 / LB - U::MASS_OP;
    h.c.coll = 0.42;
    let mut p: Pilot = hp::pilot(hp::PO { v: kt * KT, ..Default::default() });
    let mut c = p.ctl;
    let mut t = 0.0;
    while t < 40.0 {
        p.vz = hp::clamp(-h.pos.y * 0.5, -2.0, 2.0);
        c = p.step(&h, dt);
        h.step(dt, &c, &env);
        t += dt;
    }
    let pqr = |g: &HueySim| [-g.w.z, g.w.x, -g.w.y];
    let d = |axis: usize, ang: bool| {
        let side = |s: f64| {
            let mut g = h.clone();
            let dd = if ang { 0.05 } else { 0.5 };
            if ang {
                match axis {
                    0 => g.w.z -= s * dd,
                    1 => g.w.x += s * dd,
                    _ => g.w.y -= s * dd,
                }
            } else {
                let mut vf = body_vel(&g);
                vf.z += s * dd;
                g.vel = ngc_air::from_f(vf).apply_quaternion(g.q);
            }
            hold(&mut g, &c, &env, 0.6);
            let mut k = g.clone();
            let (v0, w0) = (body_vel(&k), pqr(&k));
            k.step(1.0 / 240.0, &c, &env);
            let v1 = ngc_air::to_f(k.vel.apply_quaternion(g.q.invert()));
            let w1 = pqr(&k);
            if ang { (w1[axis] - w0[axis]) * 240.0 } else { (v1.z - v0.z) * 240.0 }
        };
        (side(1.0) - side(-1.0)) / (2.0 * if ang { 0.05 } else { 0.5 })
    };
    let mut tr = Trace::new(&["Lp", "Mq", "Nr", "Zw"]);
    tr.push(0.0, vec![d(0, true), d(1, true), d(2, true), d(3, false)]);
    tr
}
