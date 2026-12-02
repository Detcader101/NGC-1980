//! The C-130H sim state as tools/golden/air/c130fm.mjs (and _support/snaps.mjs) snapshot it: load, numbers, flags.
#![allow(dead_code)]

use ngc_air::c130::*;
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
pub fn load(s: &Value) -> C130 {
    let mut a = C130::new(9.80665);
    a.pos = v3(&s["pos"]);
    a.vel = v3(&s["vel"]);
    let q = f64s(&s["q"]);
    a.q = Quaternion::new(q[0], q[1], q[2], q[3]);
    a.w = v3(&s["w"]);
    let n = |k: &str| f64_of(&s[k]);
    a.fuel = n("fuel");
    a.payload = n("payload");
    a.surf = Surf { ele: f64_of(&s["surf"]["ele"]), ail: f64_of(&s["surf"]["ail"]), rud: f64_of(&s["surf"]["rud"]) };
    a.trim = n("trim");
    a.flap = n("flap");
    a.flap_sel = n("flapSel");
    a.gear = n("gear");
    a.gear_cmd = n("gearCmd");
    a.ramp = n("ramp");
    a.ramp_cmd = n("rampCmd");
    a.door = arr(&s["door"]);
    a.door_cmd = arr(&s["doorCmd"]);
    a.auto_feather_arm = b(&s["autoFeatherArm"]);
    a.steer = n("steer");
    a.wow = arr(&s["wow"]);
    a.slip = arr(&s["slip"]);
    a.on_ground = b(&s["onGround"]);
    a.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "crash" => Some("crash"),
        "ditch" => Some("ditch"),
        d => panic!("dead {d}"),
    };
    for k in [
        "alpha", "beta", "tas", "eas", "kias", "mach", "qbar", "nz", "ny", "sep", "buffet", "rho", "sigma", "Tc",
        "tSim",
    ] {
        let x = n(k);
        match k {
            "alpha" => a.alpha = x,
            "beta" => a.beta = x,
            "tas" => a.tas = x,
            "eas" => a.eas = x,
            "kias" => a.kias = x,
            "mach" => a.mach = x,
            "qbar" => a.qbar = x,
            "nz" => a.nz = x,
            "ny" => a.ny = x,
            "sep" => a.sep = x,
            "buffet" => a.buffet = x,
            "rho" => a.rho = x,
            "sigma" => a.sigma = x,
            "Tc" => a.tc = x,
            _ => a.t_sim = x,
        }
    }
    let ap = &s["ap"];
    a.ap = ApState {
        i: f64_of(&ap["I"]),
        it: f64_of(&ap["It"]),
        ir: f64_of(&ap["Ir"]),
        thr: f64_of(&ap["thr"]),
        last_t: f64_of(&ap["lastT"]),
        k_prev: opt(&ap["kPrev"]),
        k_dot: opt(&ap["kDot"]),
        vs_f: opt(&ap["vsF"]),
        iq: opt(&ap["Iq"]),
    };
    a.battery = b(&s["battery"]);
    a.gtc = Gtc { cmd: b(&s["gtc"]["cmd"]), n: f64_of(&s["gtc"]["N"]) };
    a.bleed_valve = b(&s["bleedValve"]);
    a.nz_max = opt(&s["nzMax"]);
    a.nz_min = opt(&s["nzMin"]);
    a.hard_t = opt(&s["hardT"]);
    a.over_t = s["overT"].as_bool();
    a.wind = if s["wind"].is_object() { Some((f64_of(&s["wind"]["x"]), f64_of(&s["wind"]["z"]))) } else { None };
    a.dm = if s["dm"].is_object() {
        let d = &s["dm"];
        Some(Dm {
            prop: arr(&d["prop"]),
            flap_rate: f64_of(&d["flapRate"]),
            gear_rate: f64_of(&d["gearRate"]),
            ramp_rate: f64_of(&d["rampRate"]),
            rate: f64_of(&d["rate"]),
            auth: f64_of(&d["auth"]),
            drag: f64_of(&d["drag"]),
            steer: b(&d["steer"]),
            brakes: f64_of(&d["brakes"]),
        })
    } else {
        None
    };
    for (k, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut a.eng[k];
        x.cond = Cond::parse(e["cond"].as_str().unwrap()).unwrap();
        x.run = b(&e["run"]);
        x.n = f64_of(&e["N"]);
        x.beta = f64_of(&e["beta"]);
        x.shp = f64_of(&e["shp"]);
        x.tit = f64_of(&e["tit"]);
        x.ff = f64_of(&e["ff"]);
        x.torque = f64_of(&e["torque"]);
        x.thrust = f64_of(&e["thrust"]);
        x.qa = f64_of(&e["Qa"]);
        x.vi = arr(&e["vi"]);
        x.start = f64_of(&e["start"]);
        x.fire = match e["fire"].as_str().unwrap() {
            "" => Fire::No,
            "burning" => Fire::Burning,
            _ => Fire::Out,
        };
        x.hp = f64_of(&e["hp"]);
        x.nts = b(&e["nts"]);
        x.auto_feathered = b(&e["autoFeathered"]);
        x.lever = f64_of(&e["lever"]);
        x.light = b(&e["light"]);
        x.starter = b(&e["starter"]);
        x.peak_tit = opt(&e["peakTit"]);
        x.shp_gov = opt(&e["shpGov"]);
        x.ndot = opt(&e["Ndot"]);
        x.shp_cmd = opt(&e["shpCmd"]);
        x.was_run = e["wasRun"].as_bool();
    }
    a
}
pub fn nums(a: &C130) -> Vec<(String, f64)> {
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
        ("fuel", a.fuel),
        ("ele", a.surf.ele),
        ("ail", a.surf.ail),
        ("rud", a.surf.rud),
        ("trim", a.trim),
        ("flap", a.flap),
        ("gear", a.gear),
        ("ramp", a.ramp),
        ("door0", a.door[0]),
        ("door1", a.door[1]),
        ("steer", a.steer),
        ("alpha", a.alpha),
        ("beta", a.beta),
        ("tas", a.tas),
        ("eas", a.eas),
        ("kias", a.kias),
        ("mach", a.mach),
        ("qbar", a.qbar),
        ("nz", a.nz),
        ("ny", a.ny),
        ("sep", a.sep),
        ("buffet", a.buffet),
        ("rho", a.rho),
        ("sigma", a.sigma),
        ("Tc", a.tc),
        ("tSim", a.t_sim),
        ("gtc.N", a.gtc.n),
    ] {
        p(k, x);
    }
    for i in 0..5 {
        p(&format!("wow{i}"), a.wow[i]);
        p(&format!("slip{i}"), a.slip[i]);
    }
    for (k, x) in [("nzMax", a.nz_max), ("nzMin", a.nz_min), ("hardT", a.hard_t)] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    for (i, e) in a.eng.iter().enumerate() {
        for (k, x) in [
            ("N", e.n),
            ("beta", e.beta),
            ("shp", e.shp),
            ("tit", e.tit),
            ("ff", e.ff),
            ("torque", e.torque),
            ("thrust", e.thrust),
            ("Qa", e.qa),
            ("start", e.start),
            ("hp", e.hp),
            ("lever", e.lever),
            ("vi0", e.vi[0]),
            ("vi1", e.vi[1]),
            ("vi2", e.vi[2]),
        ] {
            p(&format!("eng{i}.{k}"), x);
        }
        for (k, x) in [("peakTit", e.peak_tit), ("shpGov", e.shp_gov), ("Ndot", e.ndot), ("shpCmd", e.shp_cmd)] {
            if let Some(x) = x {
                p(&format!("eng{i}.{k}"), x);
            }
        }
    }
    let ap = a.ap;
    for (k, x) in [("ap.I", ap.i), ("ap.It", ap.it), ("ap.Ir", ap.ir), ("ap.thr", ap.thr)] {
        p(k, x);
    }
    for (k, x) in [("ap.kPrev", ap.k_prev), ("ap.kDot", ap.k_dot), ("ap.vsF", ap.vs_f), ("ap.Iq", ap.iq)] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    v
}
pub type Flags = (bool, Option<&'static str>, Option<bool>, Vec<(Cond, bool, Fire, bool, bool, bool, Option<bool>)>);
pub fn flags(a: &C130) -> Flags {
    (
        a.on_ground,
        a.dead,
        a.over_t,
        a.eng.iter().map(|e| (e.cond, e.run, e.fire, e.nts, e.auto_feathered, e.starter, e.was_run)).collect(),
    )
}
pub fn ctl_of(c: &Value) -> Ctl {
    let a4 = |v: &Value| if v.is_array() { Some(arr::<4>(v)) } else { None };
    Ctl {
        pitch: opt(&c["pitch"]).unwrap_or(0.0),
        roll: opt(&c["roll"]).unwrap_or(0.0),
        yaw: opt(&c["yaw"]).unwrap_or(0.0),
        lever: a4(&c["lever"]),
        throttle: a4(&c["throttle"]),
        brake_l: opt(&c["brakeL"]).unwrap_or(0.0),
        brake_r: opt(&c["brakeR"]).unwrap_or(0.0),
        tiller: opt(&c["tiller"]),
        trim_rate: opt(&c["trimRate"]).unwrap_or(0.0),
    }
}
/// An event as (name, engine, value, second value, hull point).
pub type Ev = (String, Option<usize>, Option<f64>, Option<f64>, Option<usize>);
pub fn ev_of(e: &Value) -> Ev {
    let name = e["e"].as_str().unwrap().to_string();
    let (val, val2) = match name.as_str() {
        "onspeed" => (opt(&e["t"]), opt(&e["peakTit"])),
        "touchdown" => (opt(&e["vg"]), opt(&e["vy"])),
        "overstress" => (opt(&e["g"]), None),
        "hardland" => (opt(&e["vy"]), None),
        _ => (opt(&e["N"]), None),
    };
    (name, e["k"].as_u64().map(|x| x as usize), val, val2, e["i"].as_u64().map(|x| x as usize))
}
