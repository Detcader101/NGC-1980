//! Shared by the airframe golden tests (Hornet, Tomcat): restore a recorded JS state, rebuild the recorded world,
//! step once, compare everything.
#![allow(dead_code)]

use ngc_air::SurfVel;
use ngc_air::airframe::{Airframe, Carrier, Cat, Ctl, Dead, Engine, Env, Mods, Stores, Surf, TomcatState, Tow, Wire};
use ngc_air::tomcat::{self, Store, SweepMode, TAB};
use ngc_core::rng::Mulberry32;
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

pub fn vec3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
pub fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
pub fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}
fn arr3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}

/// Restore the recorded state `s` into `a` (made by the right constructor).
pub fn load(a: &mut Airframe, s: &Value) {
    a.pos = vec3(&s["pos"]);
    a.vel = vec3(&s["vel"]);
    let q = f64s(&s["q"]);
    a.q = Quaternion::new(q[0], q[1], q[2], q[3]);
    a.w = vec3(&s["w"]);
    let n = |k: &str| f64_of(&s[k]);
    a.fuel = n("fuel");
    a.gun = n("gun");
    a.gear = n("gear");
    a.gear_cmd = n("gearCmd");
    a.hook = n("hook");
    a.hook_cmd = n("hookCmd");
    a.flap_sel = n("flapSel") as usize;
    a.canopy = n("canopy");
    a.canopy_cmd = n("canopyCmd");
    a.steer = n("steer");
    a.alpha = n("alpha");
    a.beta = n("beta");
    a.tas = n("tas");
    a.eas = n("eas");
    a.mach = n("mach");
    a.qbar = n("qbar");
    a.nz = n("nz");
    a.ny = n("ny");
    a.nz_max = n("nzMax");
    a.nz_min = n("nzMin");
    a.sep = n("sep");
    a.rho = n("rho");
    a.trap_wire = n("trapWire");
    a.cat_x = n("catX");
    a.land_x = n("landX");
    a.brake_cmd = n("brakeCmd");
    a.cas = b(&s["cas"]);
    a.on_ground = b(&s["onGround"]);
    a.launch_bar = b(&s["launchBar"]);
    a.pa = b(&s["pa"]);
    a.limiter = b(&s["limiter"]);
    let o = |k: &str| opt(&s[k]);
    a.n_int = o("nInt");
    a.a_ref = o("aRef");
    a.launch_t = o("launchT");
    a.hard_t = o("hardT");
    a.nx = o("nx");
    a.trim = o("trim");
    a.stall_p = o("stallP");
    a.stall_risk = o("stallRisk");
    a.cas_active = s["casActive"].as_bool();
    a.over_t = s["overT"].as_bool();
    a.cat_clear = s["catClear"].as_bool();
    a.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "water" => Some(Dead::Water),
        "crash" => Some(Dead::Crash),
        d => panic!("dead {d}"),
    };
    let su = &s["surf"];
    a.surf = Surf {
        stab: f64_of(&su["stab"]),
        ail: f64_of(&su["ail"]),
        rud: f64_of(&su["rud"]),
        flap: f64_of(&su["flap"]),
        lef: f64_of(&su["lef"]),
        brake: f64_of(&su["brake"]),
    };
    a.wow = arr3(&s["wow"]);
    a.slip = arr3(&s["slip"]);
    a.i = arr3(&s["I"]);
    a.eng = s["eng"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| Engine {
            n: f64_of(&e["n"]),
            ab: f64_of(&e["ab"]),
            egt: f64_of(&e["egt"]),
            run: b(&e["run"]),
            start: f64_of(&e["start"]),
            thrust: f64_of(&e["thrust"]),
            ff: f64_of(&e["ff"]),
            nozzle: f64_of(&e["nozzle"]),
            oil: f64_of(&e["oil"]),
            ab_t: opt(&e["abT"]),
            thr_f: opt(&e["thrF"]),
            stalled: e["stalled"].as_bool(),
            stall_t: opt(&e["stallT"]),
            clear_t: opt(&e["clearT"]),
            power: opt(&e["power"]),
        })
        .collect();
    a.stores = if s["stores"].is_array() {
        Stores::List(
            s["stores"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| {
                    let w = match x["w"].as_str().unwrap() {
                        "aim54" => "aim54",
                        "aim7" => "aim7",
                        "aim9" => "aim9",
                        "aam" => "aam",
                        o => panic!("store {o}"),
                    };
                    Store { w, st: x["st"].as_str().unwrap().to_string(), on: b(&x["on"]) }
                })
                .collect(),
        )
    } else {
        let bl = |v: &Value| v.as_array().unwrap().iter().map(b).collect();
        Stores::Hornet { aam: bl(&s["stores"]["aam"]), bomb: bl(&s["stores"]["bomb"]) }
    };
    a.cat = if s["cat"].is_object() {
        let c = &s["cat"];
        Some(Cat { stroke: c["state"] == "stroke", t: f64_of(&c["t"]), s: f64_of(&c["s"]), v: f64_of(&c["v"]) })
    } else {
        None
    };
    a.wire = if s["wire"].is_object() {
        let w = &s["wire"];
        Some(Wire { k: f64_of(&w["k"]) as usize, a: f64_of(&w["a"]), held: f64_of(&w["held"]) })
    } else {
        None
    };
    a.tow = if s["tow"].is_object() {
        let t = &s["tow"];
        Some(Tow { lx: f64_of(&t["lx"]), lz: f64_of(&t["lz"]), hdg: opt(&t["hdg"]), v: opt(&t["v"]) })
    } else {
        None
    };
    a.fly_t = f64_of(&s["flyT"]);
    a.p.fuel_x = opt(&s["fuelX"]);
    a.tc = if s["tc"].is_object() {
        let t = &s["tc"];
        let k_cache = if t["Ksw"].is_null() {
            None
        } else {
            let vals: Vec<(&str, f64)> = TAB.iter().map(|(name, _)| (*name, f64_of(&t["K"][*name]))).collect();
            Some((f64_of(&t["Ksw"]), tomcat::with_k(tomcat::AERO, &vals)))
        };
        Some(TomcatState {
            sweep: f64_of(&t["sweep"]),
            sweep_mode: SweepMode::parse(t["sweepMode"].as_str().unwrap()),
            sweep_cmd: f64_of(&t["sweepCmd"]),
            vane: f64_of(&t["vane"]),
            rng: Mulberry32::new(t["rng"].as_u64().unwrap() as u32),
            k_cache,
        })
    } else {
        None
    };
}

/// The numbers of a state in a fixed order with their names; optional fields that are undefined are skipped.
pub fn numbers(a: &Airframe) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = Vec::new();
    let mut p = |k: &str, x: f64| v.push((k.to_string(), x));
    for (k, x) in [("pos", a.pos), ("vel", a.vel), ("w", a.w)] {
        p(&format!("{k}.x"), x.x);
        p(&format!("{k}.y"), x.y);
        p(&format!("{k}.z"), x.z);
    }
    p("q.x", a.q.x);
    p("q.y", a.q.y);
    p("q.z", a.q.z);
    p("q.w", a.q.w);
    for (k, x) in [
        ("fuel", a.fuel),
        ("gun", a.gun),
        ("gear", a.gear),
        ("gearCmd", a.gear_cmd),
        ("hook", a.hook),
        ("hookCmd", a.hook_cmd),
        ("flapSel", a.flap_sel as f64),
        ("canopy", a.canopy),
        ("canopyCmd", a.canopy_cmd),
        ("steer", a.steer),
        ("alpha", a.alpha),
        ("beta", a.beta),
        ("tas", a.tas),
        ("eas", a.eas),
        ("mach", a.mach),
        ("qbar", a.qbar),
        ("nz", a.nz),
        ("ny", a.ny),
        ("nzMax", a.nz_max),
        ("nzMin", a.nz_min),
        ("sep", a.sep),
        ("rho", a.rho),
        ("trapWire", a.trap_wire),
        ("brakeCmd", a.brake_cmd),
        ("flyT", a.fly_t),
        ("surf.stab", a.surf.stab),
        ("surf.ail", a.surf.ail),
        ("surf.rud", a.surf.rud),
        ("surf.flap", a.surf.flap),
        ("surf.lef", a.surf.lef),
        ("surf.brake", a.surf.brake),
    ] {
        p(k, x);
    }
    for i in 0..3 {
        p(&format!("wow{i}"), a.wow[i]);
        p(&format!("slip{i}"), a.slip[i]);
        p(&format!("I{i}"), a.i[i]);
    }
    for (k, x) in [
        ("nInt", a.n_int),
        ("aRef", a.a_ref),
        ("launchT", a.launch_t),
        ("hardT", a.hard_t),
        ("nx", a.nx),
        ("trim", a.trim),
        ("stallP", a.stall_p),
        ("stallRisk", a.stall_risk),
    ] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    for (i, e) in a.eng.iter().enumerate() {
        for (k, x) in [
            ("n", e.n),
            ("ab", e.ab),
            ("egt", e.egt),
            ("start", e.start),
            ("thrust", e.thrust),
            ("ff", e.ff),
            ("nozzle", e.nozzle),
            ("oil", e.oil),
        ] {
            p(&format!("eng{i}.{k}"), x);
        }
        for (k, x) in
            [("abT", e.ab_t), ("thrF", e.thr_f), ("stallT", e.stall_t), ("clearT", e.clear_t), ("power", e.power)]
        {
            if let Some(x) = x {
                p(&format!("eng{i}.{k}"), x);
            }
        }
    }
    if let Some(c) = a.cat {
        p("cat.t", c.t);
        p("cat.s", c.s);
        p("cat.v", c.v);
    }
    if let Some(w) = a.wire {
        p("wire.k", w.k as f64);
        p("wire.a", w.a);
        p("wire.held", w.held);
    }
    if let Some(t) = &a.tc {
        p("tc.sweep", t.sweep);
        p("tc.sweepCmd", t.sweep_cmd);
        p("tc.vane", t.vane);
        p("tc.rng", t.rng.state() as f64);
        if let Some((key, k)) = t.k_cache {
            p("tc.Ksw", key);
            for (name, _) in TAB.iter() {
                p(&format!("tc.K.{name}"), tomcat::get_k(&k, name));
            }
        }
    }
    v
}

pub type Flags = (
    (bool, bool, bool, bool, bool, Option<bool>),
    (Option<bool>, Option<bool>, Option<&'static str>, bool, bool, bool),
    Vec<(bool, Option<bool>)>,
);
pub fn flags(a: &Airframe) -> Flags {
    (
        (a.cas, a.on_ground, a.launch_bar, a.pa, a.limiter, a.cas_active),
        (
            a.over_t,
            a.cat_clear,
            a.dead.map(|d| d.as_str()),
            a.cat.is_some_and(|c| c.stroke),
            a.wire.is_some(),
            a.tow.is_some(),
        ),
        a.eng.iter().map(|e| (e.run, e.stalled)).collect(),
    )
}

pub fn ctl_of(c: &Value) -> Ctl {
    Ctl {
        pitch: f64_of(&c["pitch"]),
        roll: f64_of(&c["roll"]),
        yaw: f64_of(&c["yaw"]),
        throttle: f64s(&c["throttle"]),
        brake_l: f64_of(&c["brakeL"]),
        brake_r: f64_of(&c["brakeR"]),
    }
}
fn mods_of(m: &Value) -> Option<Mods> {
    if m.is_null() {
        return None;
    }
    Some(Mods {
        eng: f64s(&m["eng"]),
        hyd: f64_of(&m["hyd"]),
        fcs_ok: b(&m["fcsOk"]),
        gear_ok: b(&m["gearOk"]),
        hook_ok: b(&m["hookOk"]),
        fire: m["fire"].as_array().map(|f| f.iter().map(b).collect()),
    })
}

/// Run `f` in the world a recorded `desc` names.
pub fn with_env<R>(d: &Value, f: impl FnOnce(&Env) -> R) -> R {
    let mods = mods_of(&d["mods"]);
    let num = |k: &str| f64_of(&d[k]);
    match d["kind"].as_str().unwrap() {
        "flat" => {
            let g = num("g");
            let wet = b(&d["water"]);
            f(&Env { ground_y: &move |_, _| g, water: Some(&move |_, _| wet), surf_vel: None, carrier: None, mods })
        }
        "carrier" => {
            let (cx, cz, yaw, co, si, vx, vz, w) =
                (num("x"), num("z"), num("yaw"), num("co"), num("si"), num("vx"), num("vz"), num("w"));
            let att =
                if d["att"].is_object() { Some((f64_of(&d["att"]["pitch"]), f64_of(&d["att"]["roll"]))) } else { None };
            let land_ang = opt(&d["landAng"]);
            let on_deck = move |x: f64, z: f64| {
                let dx = x - cx;
                let dz = z - cz;
                let lx = dx * co - dz * si;
                let lz = dx * si + dz * co;
                let mut hw = 14.0 * 0.97;
                if lz < -44.0 {
                    hw *= ngc_core::jsmath::max(0.0, (lz + 66.0) / 22.0);
                }
                lx.abs() < hw && lz > -66.0 && lz < 60.0
            };
            let gy = move |x: f64, z: f64| if on_deck(x, z) { 8.0 } else { 0.0 };
            let water = move |x: f64, z: f64| !on_deck(x, z);
            let sv =
                move |x: f64, z: f64| if on_deck(x, z) { Some(SurfVel { vx, vy: 0.0, vz, w, cx, cz }) } else { None };
            let carrier = move || Some(Carrier { x: cx, z: cz, yaw, deck: 8.0, deck_at: None, att, land_ang });
            f(&Env { ground_y: &gy, water: Some(&water), surf_vel: Some(&sv), carrier: Some(&carrier), mods })
        }
        k => panic!("env kind {k}"),
    }
}

/// An event as (name, engine, value, wire).
type Ev = (String, Option<usize>, Option<f64>, Option<usize>);
fn event_tuple(e: &Value) -> Ev {
    let val = ["g", "vy", "vg", "v"].iter().find_map(|k| opt(&e[*k]));
    (
        e["e"].as_str().unwrap().to_string(),
        e["k"].as_u64().map(|x| x as usize),
        val,
        e["wire"].as_u64().map(|x| x as usize),
    )
}

/// One frame step from every recorded state of `file`; `make` builds a fresh sim for a case's gravity.
pub fn replay(file: &str, label: &str, make: impl Fn(f64) -> Airframe) {
    replay_cases(file, label, |_, g| Some(make(g)));
}

/// [`replay`] with the sim chosen by case name (`None` skips the case).
pub fn replay_cases(file: &str, label: &str, make: impl Fn(&str, f64) -> Option<Airframe>) {
    let g = Golden::load(file);
    let (mut got_all, mut want_all) = (Vec::new(), Vec::new());
    let (mut records, mut bad) = (0usize, Vec::new());
    let mut worst: Vec<(f64, String)> = Vec::new();
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        let name = case["name"].as_str().unwrap();
        let grav = f64_of(&case["input"]["G"]);
        if make(name, grav).is_none() {
            continue;
        }
        for (k, st) in steps.iter().enumerate() {
            records += 1;
            let mut a = make(name, grav).unwrap();
            load(&mut a, &st["before"]);
            let ctl = ctl_of(&st["ctl"]);
            let dt = f64_of(&st["dt"]);
            let evs: Vec<Ev> = with_env(&st["env"], |env| {
                a.step(dt, &ctl, env).iter().map(|e| (e.e.to_string(), e.k, e.val, e.wire)).collect()
            });
            let mut want = make(name, grav).unwrap();
            load(&mut want, &st["after"]);
            let at = format!("{name}#{k}");
            let (gn, wn) = (numbers(&a), numbers(&want));
            if gn.iter().map(|x| &x.0).ne(wn.iter().map(|x| &x.0)) {
                bad.push(format!(
                    "{at}: fields differ: {:?} vs {:?}",
                    gn.iter().map(|x| &x.0).collect::<Vec<_>>(),
                    wn.iter().map(|x| &x.0).collect::<Vec<_>>()
                ));
                continue;
            }
            let mut lw = (0.0f64, String::new());
            for ((kg, x), (_, y)) in gn.iter().zip(&wn) {
                got_all.push(*x);
                want_all.push(*y);
                if !Tol::DEFAULT.ok(*x, *y) {
                    let rel = (x - y).abs() / x.abs().max(y.abs());
                    if rel > lw.0 {
                        lw = (rel, kg.clone());
                    }
                }
            }
            if lw.0 > 0.0 {
                worst.push((lw.0, format!("{at} {}", lw.1)));
            }
            if flags(&a) != flags(&want) {
                bad.push(format!("{at}: flags {:?} want {:?}", flags(&a), flags(&want)));
            }
            if a.stores != want.stores {
                bad.push(format!("{at}: stores differ"));
            }
            if a.tc.as_ref().map(|t| t.sweep_mode) != want.tc.as_ref().map(|t| t.sweep_mode) {
                bad.push(format!("{at}: sweep mode differs"));
            }
            let wevs: Vec<_> = st["events"].as_array().unwrap().iter().map(event_tuple).collect();
            let names = |v: &[Ev]| v.iter().map(|e| (e.0.clone(), e.1, e.3)).collect::<Vec<_>>();
            if names(&evs) != names(&wevs) {
                bad.push(format!("{at}: events {evs:?} want {wevs:?}"));
            } else {
                for (e, w) in evs.iter().zip(&wevs) {
                    if let (Some(x), Some(y)) = (e.2, w.2) {
                        got_all.push(x);
                        want_all.push(y);
                    } else if e.2.is_some() != w.2.is_some() {
                        bad.push(format!("{at}: event value {e:?} want {w:?}"));
                    }
                }
            }
        }
    }
    worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for w in worst.iter().take(12) {
        println!("  outside: {:.3e} {}", w.0, w.1);
    }
    for f in bad.iter().take(20) {
        println!("  BAD {f}");
    }
    println!("{records} recorded steps");
    let st = compare(label, &got_all, &want_all, Tol::DEFAULT);
    assert!(bad.is_empty(), "{} records with fields / flags / events differing\n{}", bad.len(), st.summary());
    st.assert_ok();
}
