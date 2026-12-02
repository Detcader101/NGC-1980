//! The SR-71A sim state as tools/golden/air/sr71fm.mjs (and _support/snaps.mjs) snapshot it: load, numbers, flags.
#![allow(dead_code)]

use ngc_air::sr71::*;
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Value, f64_of, f64s};

pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}
pub fn v3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
pub fn arr<const N: usize>(v: &Value) -> [f64; N] {
    let a = f64s(v);
    std::array::from_fn(|i| a[i])
}
pub fn arrb(v: &Value) -> [bool; 2] {
    [b(&v[0]), b(&v[1])]
}
pub fn pitch_mode(v: &Value) -> Option<ApPitch> {
    match v.as_str()? {
        "att" => Some(ApPitch::Att),
        "keas" => Some(ApPitch::Keas),
        "mach" => Some(ApPitch::Mach),
        "alt" => Some(ApPitch::Alt),
        p => panic!("ap pitch {p}"),
    }
}
pub fn load(s: &Value) -> Sr71 {
    let mut a = Sr71::new(9.80665, 0);
    a.pos = v3(&s["pos"]);
    a.vel = v3(&s["vel"]);
    let q = f64s(&s["q"]);
    a.q = Quaternion::new(q[0], q[1], q[2], q[3]);
    a.w = v3(&s["w"]);
    let n = |k: &str| f64_of(&s[k]);
    let sf = &s["surf"];
    a.surf = Surf {
        elev_l: f64_of(&sf["elevL"]),
        elev_r: f64_of(&sf["elevR"]),
        pitch: f64_of(&sf["pitch"]),
        roll: f64_of(&sf["roll"]),
        rud: f64_of(&sf["rud"]),
    };
    a.wow = arr(&s["wow"]);
    a.slip = arr(&s["slip"]);
    a.strut = arr(&s["strut"]);
    a.chute = match s["chute"].as_str().unwrap() {
        "stowed" => Chute::Stowed,
        "deployed" => Chute::Deployed,
        "failed" => Chute::Failed,
        "jettisoned" => Chute::Jettisoned,
        c => panic!("chute {c}"),
    };
    a.on_ground = b(&s["onGround"]);
    a.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "crash" => Some("crash"),
        "ditch" => Some("ditch"),
        d => panic!("dead {d}"),
    };
    a.spike_auto = s["spikeMode"].as_str().unwrap() == "auto";
    a.spike_manual = arr(&s["spikeManual"]);
    a.restart_arm = b(&s["restartArm"]);
    a.sas = [b(&s["sas"]["pitch"]), b(&s["sas"]["roll"]), b(&s["sas"]["yaw"])];
    a.limiter = b(&s["limiter"]);
    a.rand = Rand::Mulberry(Mulberry32::new(s["rng"].as_u64().unwrap() as u32));
    let ap = &s["ap"];
    a.ap = Ap {
        on: b(&ap["on"]),
        pitch: pitch_mode(&ap["pitch"]).unwrap(),
        roll_hdg: ap["roll"].as_str().unwrap() == "hdg",
        keas: f64_of(&ap["keas"]),
        mach: f64_of(&ap["mach"]),
        alt: f64_of(&ap["alt"]),
        hdg: f64_of(&ap["hdg"]),
        att: f64_of(&ap["att"]),
        bank: f64_of(&ap["bank"]),
        i: f64_of(&ap["I"]),
        last: pitch_mode(&ap["last"]),
        g: opt(&ap["g"]),
        k_prev: opt(&ap["kPrev"]),
        k_dot: opt(&ap["kDot"]),
        m_prev: opt(&ap["mPrev"]),
        m_dot: opt(&ap["mDot"]),
    };
    for (k, x) in [
        ("fuel", &mut a.fuel),
        ("trim", &mut a.trim),
        ("gear", &mut a.gear),
        ("gearCmd", &mut a.gear_cmd),
        ("canopy", &mut a.canopy),
        ("canopyCmd", &mut a.canopy_cmd),
        ("steer", &mut a.steer),
        ("alpha", &mut a.alpha),
        ("beta", &mut a.beta),
        ("tas", &mut a.tas),
        ("eas", &mut a.eas),
        ("kias", &mut a.kias),
        ("keas", &mut a.keas),
        ("mach", &mut a.mach),
        ("qbar", &mut a.qbar),
        ("nz", &mut a.nz),
        ("ny", &mut a.ny),
        ("rho", &mut a.rho),
        ("sigma", &mut a.sigma),
        ("altFt", &mut a.alt_ft),
        ("isaT", &mut a.isa_t),
        ("cit", &mut a.cit),
        ("skinT", &mut a.skin_t),
        ("burst", &mut a.burst),
        ("leak", &mut a.leak),
        ("refuel", &mut a.refuel),
        ("tSim", &mut a.t_sim),
        ("wheelRot", &mut a.wheel_rot),
        ("nzMax", &mut a.nz_max),
        ("nzMin", &mut a.nz_min),
        ("overspeedT", &mut a.overspeed_t),
        ("damage", &mut a.damage),
    ] {
        *x = n(k);
    }
    a.gear_t = opt(&s["gearT"]);
    a.hard_t = opt(&s["hardT"]);
    a.chute_infl = opt(&s["chuteInfl"]);
    a.over_g = s["overG"].as_bool();
    a.os_ev = s["osEv"].as_bool();
    a.tyre_ev = s["tyreEv"].as_bool();
    a.force_unstart = s["forceUnstart"].as_u64().map(|k| k as usize);
    if s["dm"].is_object() {
        let d = &s["dm"];
        a.dm = Some(Dm {
            thrust: arr(&d["thrust"]),
            unstart_hz: arr(&d["unstartHz"]),
            spike_stuck: arrb(&d["spikeStuck"]),
            no_restart: arrb(&d["noRestart"]),
            egt: arr(&d["egt"]),
            rate: f64_of(&d["rate"]),
            gear_rate: f64_of(&d["gearRate"]),
            steer: b(&d["steer"]),
            brakes: f64_of(&d["brakes"]),
            gear_tol: f64_of(&d["gearTol"]),
            chute_bad: b(&d["chuteBad"]),
            drag: f64_of(&d["drag"]),
        });
    }
    for (k, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut a.eng[k];
        let n = |k: &str| f64_of(&e[k]);
        *x = Engine {
            n: n("n"),
            ab: n("ab"),
            run: b(&e["run"]),
            start: n("start"),
            thrust: n("thrust"),
            ff: n("ff"),
            egt: n("egt"),
            nozzle: n("nozzle"),
            spike: n("spike"),
            bypass: n("bypass"),
            unstart: n("unstart"),
            restart: n("restart"),
            cit: n("cit"),
            over_t: n("overT"),
            damaged: n("damaged"),
            thr: n("thr"),
            ab_fill: opt(&e["abFill"]),
            lit: e["lit"].as_bool(),
            calm: opt(&e["calm"]),
        };
    }
    a
}
pub fn nums(a: &Sr71) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = vec![];
    let mut p = |k: &str, x: f64| v.push((k.into(), x));
    for (k, x) in [("pos", a.pos), ("vel", a.vel), ("w", a.w)] {
        p(&format!("{k}.x"), x.x);
        p(&format!("{k}.y"), x.y);
        p(&format!("{k}.z"), x.z);
    }
    for (k, x) in [
        ("q.x", a.q.x),
        ("q.y", a.q.y),
        ("q.z", a.q.z),
        ("q.w", a.q.w),
        ("elevL", a.surf.elev_l),
        ("elevR", a.surf.elev_r),
        ("surf.pitch", a.surf.pitch),
        ("surf.roll", a.surf.roll),
        ("surf.rud", a.surf.rud),
        ("fuel", a.fuel),
        ("trim", a.trim),
        ("gear", a.gear),
        ("gearCmd", a.gear_cmd),
        ("canopy", a.canopy),
        ("steer", a.steer),
        ("alpha", a.alpha),
        ("beta", a.beta),
        ("tas", a.tas),
        ("eas", a.eas),
        ("kias", a.kias),
        ("keas", a.keas),
        ("mach", a.mach),
        ("qbar", a.qbar),
        ("nz", a.nz),
        ("ny", a.ny),
        ("rho", a.rho),
        ("sigma", a.sigma),
        ("altFt", a.alt_ft),
        ("isaT", a.isa_t),
        ("cit", a.cit),
        ("skinT", a.skin_t),
        ("burst", a.burst),
        ("leak", a.leak),
        ("tSim", a.t_sim),
        ("wheelRot", a.wheel_rot),
        ("nzMax", a.nz_max),
        ("nzMin", a.nz_min),
        ("overspeedT", a.overspeed_t),
        ("damage", a.damage),
        ("ap.I", a.ap.i),
    ] {
        p(k, x);
    }
    for i in 0..3 {
        p(&format!("wow{i}"), a.wow[i]);
        p(&format!("slip{i}"), a.slip[i]);
        p(&format!("strut{i}"), a.strut[i]);
    }
    for (k, x) in [
        ("gearT", a.gear_t),
        ("hardT", a.hard_t),
        ("chuteInfl", a.chute_infl),
        ("ap.g", a.ap.g),
        ("ap.kPrev", a.ap.k_prev),
        ("ap.kDot", a.ap.k_dot),
        ("ap.mPrev", a.ap.m_prev),
        ("ap.mDot", a.ap.m_dot),
    ] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    for (i, e) in a.eng.iter().enumerate() {
        for (k, x) in [
            ("n", e.n),
            ("ab", e.ab),
            ("start", e.start),
            ("thrust", e.thrust),
            ("ff", e.ff),
            ("egt", e.egt),
            ("nozzle", e.nozzle),
            ("spike", e.spike),
            ("bypass", e.bypass),
            ("unstart", e.unstart),
            ("restart", e.restart),
            ("cit", e.cit),
            ("overT", e.over_t),
            ("damaged", e.damaged),
            ("thr", e.thr),
        ] {
            p(&format!("eng{i}.{k}"), x);
        }
        for (k, x) in [("abFill", e.ab_fill), ("calm", e.calm)] {
            if let Some(x) = x {
                p(&format!("eng{i}.{k}"), x);
            }
        }
    }
    v
}
pub type Flags = (
    bool,
    Option<&'static str>,
    Chute,
    Option<ApPitch>,
    [Option<bool>; 3],
    Option<usize>,
    u32,
    Vec<(bool, Option<bool>)>,
);
pub fn flags(a: &Sr71) -> Flags {
    let rng = match &a.rand {
        Rand::Mulberry(r) => r.state(),
        Rand::Const(_) => 0,
    };
    (
        a.on_ground,
        a.dead,
        a.chute,
        a.ap.last,
        [a.over_g, a.os_ev, a.tyre_ev],
        a.force_unstart,
        rng,
        a.eng.iter().map(|e| (e.run, e.lit)).collect(),
    )
}
pub fn ctl_of(c: &Value) -> Ctl {
    Ctl {
        pitch: opt(&c["pitch"]).unwrap_or(0.0),
        roll: opt(&c["roll"]).unwrap_or(0.0),
        yaw: opt(&c["yaw"]).unwrap_or(0.0),
        throttle: if c["throttle"].is_array() { Some(arr::<2>(&c["throttle"])) } else { None },
        brake_l: opt(&c["brakeL"]).unwrap_or(0.0),
        brake_r: opt(&c["brakeR"]).unwrap_or(0.0),
        trim_rate: opt(&c["trimRate"]).unwrap_or(0.0),
    }
}
/// An event as (name, engine, value, second value, third value, hull point).
pub type Ev = (String, Option<usize>, Option<f64>, Option<f64>, Option<f64>, Option<usize>);
pub fn ev_of(e: &Value) -> Ev {
    let name = e["e"].as_str().unwrap().to_string();
    let (v1, v2, v3) = match name.as_str() {
        "touchdown" => (opt(&e["vg"]), opt(&e["vy"]), opt(&e["kias"])),
        "airborne" => (None, None, opt(&e["kias"])),
        "overstress" => (opt(&e["g"]), None, None),
        "hardland" => (opt(&e["vy"]), None, None),
        _ => (None, None, None),
    };
    (name, e["k"].as_u64().map(|x| x as usize), v1, v2, v3, e["i"].as_u64().map(|x| x as usize))
}
