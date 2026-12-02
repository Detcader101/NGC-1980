//! Shared by the rotary golden tests (MV-22, WASP): restore rotor.js / rb.js states, list their numbers, rebuild the
//! recorded ground. (ch46_golden.rs, the first of them, has the same helpers inline.)
#![allow(dead_code)]

use ngc_air::rotary::rb::{Body, Ground, Surf, Touch};
use ngc_air::rotary::rotor::Rotor;
use ngc_core::jsmath as m;
use ngc_golden::{Value, f64_of, f64s};

pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}
pub fn a3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
pub fn load_rotor(r: &mut Rotor, s: &Value) {
    let n = |k: &str| f64_of(&s[k]);
    r.li = n("li");
    r.tx = n("tx");
    r.ty = n("ty");
    r.t = n("T");
    r.q = n("Q");
    r.ct = n("ct");
    r.cq = n("cq");
    r.mu = n("mu");
    r.lam = n("lam");
    r.lc = n("lc");
    r.stall = n("stall");
    r.vrs = n("vrs");
    r.ge = n("ge");
    r.a_ret = n("aRet");
    r.power = n("power");
    r.vi = n("vi");
    r.f = a3(&s["F"]);
    r.m = a3(&s["M"]);
    r.clock = opt(&s["_t"]);
}
pub fn rotor_nums(nm: &str, r: &Rotor, v: &mut Vec<(String, f64)>) {
    for (k, x) in [
        ("li", r.li),
        ("tx", r.tx),
        ("ty", r.ty),
        ("T", r.t),
        ("Q", r.q),
        ("ct", r.ct),
        ("cq", r.cq),
        ("mu", r.mu),
        ("lam", r.lam),
        ("lc", r.lc),
        ("stall", r.stall),
        ("vrs", r.vrs),
        ("ge", r.ge),
        ("aRet", r.a_ret),
        ("power", r.power),
        ("vi", r.vi),
    ] {
        v.push((format!("{nm}.{k}"), x));
    }
    for i in 0..3 {
        v.push((format!("{nm}.F{i}"), r.f[i]));
        v.push((format!("{nm}.M{i}"), r.m[i]));
    }
    if let Some(t) = r.clock {
        v.push((format!("{nm}._t"), t));
    }
}
pub fn load_body(bd: &mut Body, s: &Value) {
    bd.pos = a3(&s["pos"]);
    bd.vel = a3(&s["vel"]);
    let q = f64s(&s["q"]);
    bd.q = [q[0], q[1], q[2], q[3]];
    bd.w = a3(&s["w"]);
    bd.f = a3(&s["F"]);
    bd.m = a3(&s["M"]);
    bd.contacts = f64_of(&s["contacts"]);
    bd.load = f64_of(&s["load"]);
    bd.landed = b(&s["landed"]);
    bd.agl = f64_of(&s["agl"]);
    bd.wet = b(&s["wet"]);
    bd.gear_down = b(&s["gearDown"]);
    bd.max_sink = f64_of(&s["maxSink"]);
    bd.obstructed = b(&s["obstructed"]);
    bd.touch = if s["touch"].is_null() {
        None
    } else {
        Some(Touch { vy: f64_of(&s["touch"]["vy"]), hs: f64_of(&s["touch"]["hs"]) })
    };
    for (i, sl) in s["slip"].as_array().unwrap().iter().enumerate() {
        let a = f64s(sl);
        bd.slip[i] = [a[0], a[1]];
    }
    bd.was_down = b(&s["wasDown"]);
    bd.nsum_prev = f64_of(&s["nsumPrev"]);
    for (i, g) in s["gear"].as_array().unwrap().iter().enumerate() {
        bd.gear[i].mu = f64_of(&g["mu"]);
        bd.gear[i].mu_s = opt(&g["muS"]);
    }
}
pub fn body_nums(bd: &Body, v: &mut Vec<(String, f64)>) {
    for i in 0..3 {
        v.push((format!("pos{i}"), bd.pos[i]));
        v.push((format!("vel{i}"), bd.vel[i]));
        v.push((format!("w{i}"), bd.w[i]));
        v.push((format!("F{i}"), bd.f[i]));
        v.push((format!("M{i}"), bd.m[i]));
    }
    for i in 0..4 {
        v.push((format!("q{i}"), bd.q[i]));
    }
    for (k, x) in [
        ("contacts", bd.contacts),
        ("load", bd.load),
        ("agl", bd.agl),
        ("maxSink", bd.max_sink),
        ("nsumPrev", bd.nsum_prev),
    ] {
        v.push((format!("body.{k}"), x));
    }
    for (i, s) in bd.slip.iter().enumerate() {
        v.push((format!("slip{i}"), s[0]));
        v.push((format!("slip{i}'"), s[1]));
    }
    for (i, g) in bd.gear.iter().enumerate() {
        v.push((format!("gear{i}.mu"), g.mu));
        if let Some(x) = g.mu_s {
            v.push((format!("gear{i}.muS"), x));
        }
    }
}
pub fn body_flags(bd: &Body) -> (bool, bool, bool, bool, bool, bool) {
    (bd.landed, bd.wet, bd.obstructed, bd.was_down, bd.touch.is_some(), bd.gear_down)
}
/// Run `f` with the ground a recorded desc names (flat / step / deck).
pub fn with_ground<R>(d: &Value, f: impl FnOnce(&Ground) -> R) -> R {
    let num = |k: &str| f64_of(&d[k]);
    match d["kind"].as_str().unwrap() {
        "flat" => {
            let g = num("g");
            let wet = b(&d["water"]);
            f(&Ground { ground_y: &move |_, _| g, water: Some(&move |_, _| wet), surf_vel: None })
        }
        "step" => {
            let (g0, g1, ze) = (num("g0"), num("g1"), num("zEdge"));
            f(&Ground {
                ground_y: &move |_, z| if z < ze { g1 } else { g0 },
                water: Some(&|_, _| false),
                surf_vel: None,
            })
        }
        "deck" => {
            let (cx, cz, r, hh, vx, vz, w) = (num("x"), num("z"), num("r"), num("h"), num("vx"), num("vz"), num("w"));
            let sv = move |_: f64, _: f64| Some(Surf { vx, vz, w, cx, cz });
            f(&Ground {
                ground_y: &move |x, z| if m::hypot2(x - cx, z - cz) < r { hh } else { -500.0 },
                water: Some(&|_, _| false),
                surf_vel: Some(&sv),
            })
        }
        k => panic!("ground {k}"),
    }
}
