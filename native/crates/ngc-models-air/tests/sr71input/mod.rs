//! The SR-71A cockpit's update arguments as tools/golden/models/_support/sr71cockpit-script.mjs records them, read
//! into the port's input types (an absent number is 0, `filmRemain` 2000: the JS's `||` / `??`); shared by
//! tests/sr71update.rs and tests/canvas_sr71cockpit.rs.
#![allow(dead_code)]

use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Value, f64s};
use ngc_models_air::sr71draw::{Sr71Airframe, Sr71Controls, Sr71Dm, Sr71Engine, Sr71Extra, Sr71Map};

fn f(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or_else(|| panic!("{k}: a number"))
}
fn or0(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

pub fn airframe(a: &Value) -> Sr71Airframe {
    let q = f64s(&a["q"]);
    let vel = f64s(&a["vel"]);
    let eng = |e: &Value| Sr71Engine {
        n: f(e, "n"),
        egt: f(e, "egt"),
        nozzle: f(e, "nozzle"),
        ff: f(e, "ff"),
        spike: f(e, "spike"),
        bypass: f(e, "bypass"),
        unstart: f(e, "unstart"),
        thr: or0(e, "thr"),
    };
    Sr71Airframe {
        q: Quaternion::new(q[0], q[1], q[2], q[3]),
        vel: Vector3::new(vel[0], vel[1], vel[2]),
        keas: f(a, "keas"),
        mach: f(a, "mach"),
        alt_ft: f(a, "altFt"),
        alpha: f(a, "alpha"),
        cit: f(a, "cit"),
        sigma: f(a, "sigma"),
        skin_t: f(a, "skinT"),
        nz: f(a, "nz"),
        nz_max: f(a, "nzMax"),
        trim: f(a, "trim"),
        eng: [eng(&a["eng"][0]), eng(&a["eng"][1])],
        dm: (!a["dm"].is_null()).then(|| {
            let h = &a["dm"]["hydP"];
            let o = f64s(&a["dm"]["oil"]);
            Sr71Dm { oil: [o[0], o[1]], hyd_p: [f(h, "L"), f(h, "R"), f(h, "A"), f(h, "B")] }
        }),
    }
}

pub fn controls(c: &Value) -> Sr71Controls {
    Sr71Controls {
        throttle: (!c["throttle"].is_null()).then(|| {
            let t = f64s(&c["throttle"]);
            [t[0], t[1]]
        }),
        pitch: or0(c, "pitch"),
        roll: or0(c, "roll"),
        yaw: or0(c, "yaw"),
    }
}

pub fn extra(x: &Value) -> Sr71Extra {
    let m = &x["map"];
    Sr71Extra {
        brg: or0(x, "brg"),
        wpt_nm: or0(x, "wptNm"),
        wpt_rel: x["wptRel"].as_array().map(|a| [a[0].as_f64().unwrap(), a[1].as_f64().unwrap()]),
        time: or0(x, "time"),
        sched: or0(x, "sched"),
        recon: x["recon"].as_bool().unwrap_or(false),
        recon_ok: x["reconOk"].as_bool().unwrap_or(false),
        film: or0(x, "film"),
        film_remain: x["filmRemain"].as_f64().unwrap_or(2000.0),
        caution: x["caution"].as_bool().unwrap_or(false),
        map: (m.is_object()).then(|| Sr71Map {
            x: f(m, "x"),
            z: f(m, "z"),
            bound: f(m, "bound"),
            range: f(m, "range"),
            trail: m["trail"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| (f(p, "x"), f(p, "z"), p["on"].as_bool().unwrap()))
                .collect(),
            strips: m["strips"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| [f(s, "x0"), f(s, "z0"), f(s, "x1"), f(s, "z1"), f(s, "w")])
                .collect(),
            marks: m["marks"].as_array().unwrap().iter().map(|p| [f(p, "x"), f(p, "z")]).collect(),
            swath: f(m, "swath"),
            ok: m["ok"].as_bool().unwrap(),
        }),
    }
}
