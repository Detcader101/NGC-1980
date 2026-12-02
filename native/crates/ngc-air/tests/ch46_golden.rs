//! ngc-air's CH-46E (and the rotary kit under it: rb.js, rotor.js, pilot.js) against the JS:
//! native/golden/air/ch46fm.json (exporter tools/golden/air/ch46fm.mjs). One frame step from each recorded state.
//! `cargo test -p ngc-air --test ch46_golden -- --nocapture`

use ngc_air::rotary::ch46::{Ch46, Ctl, Env, Mods};
use ngc_air::rotary::pilot::{CH46_PILOT, Cmd, Integrators, Pilot, State, Stick};
use ngc_air::rotary::rb::{Body, Ground, Surf, Touch, attitude, hypot4, q_from_ypr, qnorm};
use ngc_air::rotary::rotor::{Rotor, inflow_target, vrs_level};
use ngc_core::jsmath as m;
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}
fn a3(v: &Value) -> [f64; 3] {
    let a = f64s(v);
    [a[0], a[1], a[2]]
}
fn load_rotor(r: &mut Rotor, s: &Value) {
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
fn load_body(bd: &mut Body, s: &Value) {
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
fn mods_of(m: &Value) -> Option<Mods> {
    if m.is_null() {
        return None;
    }
    Some(Mods {
        sas_ok: m["sasOk"].as_bool(),
        lift_f: opt(&m["liftF"]),
        lift_a: opt(&m["liftA"]),
        vib: opt(&m["vib"]),
        fuel: opt(&m["fuel"]),
        eng: [m["eng0"].as_bool(), m["eng1"].as_bool()],
        eng_k: [opt(&m["engK0"]), opt(&m["engK1"])],
    })
}
fn load(s: &Value) -> Ch46 {
    let mut c = Ch46::new(9.81);
    let n = |k: &str| f64_of(&s[k]);
    c.payload = n("payload");
    c.fuel_kg = n("fuelKg");
    c.omega = n("omega");
    for (i, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        let x = &mut c.eng[i];
        x.on = b(&e["on"]);
        x.ok = b(&e["ok"]);
        x.lit = b(&e["lit"]);
        x.n1 = f64_of(&e["n1"]);
        x.p = f64_of(&e["p"]);
        x.q = f64_of(&e["q"]);
    }
    c.c.coll = f64_of(&s["c"]["coll"]);
    c.c.lon = f64_of(&s["c"]["lon"]);
    c.c.lat = f64_of(&s["c"]["lat"]);
    c.c.ped = f64_of(&s["c"]["ped"]);
    c.sas = b(&s["sas"]);
    c.lct = n("lct");
    c.ias = n("ias");
    c.vz = n("vz");
    c.agl = n("agl");
    c.landed = b(&s["landed"]);
    c.torque = n("torque");
    c.power = n("power");
    c.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "collision" => Some("collision"),
        "crash" => Some("crash"),
        "water" => Some("water"),
        "rollover" => Some("rollover"),
        d => panic!("dead {d}"),
    };
    c.rho = n("rho");
    c.vib = n("vib");
    c.gov_i = opt(&s["govI"]);
    c.live = opt(&s["live"]);
    c.p_avail = opt(&s["pAvail"]);
    c.mods = mods_of(&s["mods"]);
    load_rotor(&mut c.rf, &s["rf"]);
    load_rotor(&mut c.ra, &s["ra"]);
    load_body(&mut c.body, &s["body"]);
    c
}
fn nums(c: &Ch46) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = vec![];
    let mut p = |k: &str, x: f64| v.push((k.into(), x));
    for (k, x) in [
        ("omega", c.omega),
        ("lct", c.lct),
        ("ias", c.ias),
        ("vz", c.vz),
        ("agl", c.agl),
        ("torque", c.torque),
        ("power", c.power),
        ("rho", c.rho),
        ("vib", c.vib),
        ("c.coll", c.c.coll),
        ("c.lon", c.c.lon),
        ("c.lat", c.c.lat),
        ("c.ped", c.c.ped),
        ("payload", c.payload),
        ("fuelKg", c.fuel_kg),
    ] {
        p(k, x);
    }
    for (k, x) in [("govI", c.gov_i), ("live", c.live), ("pAvail", c.p_avail)] {
        if let Some(x) = x {
            p(k, x);
        }
    }
    for (i, e) in c.eng.iter().enumerate() {
        p(&format!("eng{i}.n1"), e.n1);
        p(&format!("eng{i}.p"), e.p);
        p(&format!("eng{i}.q"), e.q);
    }
    for (nm, r) in [("rf", &c.rf), ("ra", &c.ra)] {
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
            p(&format!("{nm}.{k}"), x);
        }
        for i in 0..3 {
            p(&format!("{nm}.F{i}"), r.f[i]);
            p(&format!("{nm}.M{i}"), r.m[i]);
        }
        if let Some(t) = r.clock {
            p(&format!("{nm}._t"), t);
        }
    }
    let bd = &c.body;
    for i in 0..3 {
        p(&format!("pos{i}"), bd.pos[i]);
        p(&format!("vel{i}"), bd.vel[i]);
        p(&format!("w{i}"), bd.w[i]);
        p(&format!("F{i}"), bd.f[i]);
        p(&format!("M{i}"), bd.m[i]);
    }
    for i in 0..4 {
        p(&format!("q{i}"), bd.q[i]);
    }
    for (k, x) in [
        ("contacts", bd.contacts),
        ("load", bd.load),
        ("agl", bd.agl),
        ("maxSink", bd.max_sink),
        ("nsumPrev", bd.nsum_prev),
    ] {
        p(&format!("body.{k}"), x);
    }
    for (i, s) in bd.slip.iter().enumerate() {
        p(&format!("slip{i}"), s[0]);
        p(&format!("slip{i}'"), s[1]);
    }
    for (i, g) in bd.gear.iter().enumerate() {
        p(&format!("gear{i}.mu"), g.mu);
        if let Some(x) = g.mu_s {
            p(&format!("gear{i}.muS"), x);
        }
    }
    v
}
fn ctl_of(c: &Value) -> Ctl {
    Ctl {
        coll: opt(&c["coll"]),
        lon: opt(&c["lon"]),
        lat: opt(&c["lat"]),
        ped: opt(&c["ped"]),
        sas: c["sas"].as_bool(),
        brake: opt(&c["brake"]),
        beep: opt(&c["beep"]).unwrap_or(0.0),
        ecl: [opt(&c["ecl0"]), opt(&c["ecl1"])],
        start: [c["start0"].as_bool().unwrap_or(false), c["start1"].as_bool().unwrap_or(false)],
        eng: [c["eng0"].as_bool(), c["eng1"].as_bool()],
        rbrake: c["rbrake"].as_bool().unwrap_or(false),
    }
}
fn with_env<R>(d: &Value, f: impl FnOnce(&Env) -> R) -> R {
    let mods = mods_of(&d["mods"]);
    let rho = opt(&d["rho"]);
    let floats = d["floats"].as_bool().unwrap_or(false);
    let num = |k: &str| f64_of(&d[k]);
    match d["kind"].as_str().unwrap() {
        "flat" => {
            let g = num("g");
            let wet = b(&d["water"]);
            f(&Env {
                ground: Ground { ground_y: &move |_, _| g, water: Some(&move |_, _| wet), surf_vel: None },
                mods,
                rho,
                floats,
            })
        }
        "step" => {
            let (g0, g1, ze) = (num("g0"), num("g1"), num("zEdge"));
            f(&Env {
                ground: Ground {
                    ground_y: &move |_, z| if z < ze { g1 } else { g0 },
                    water: Some(&|_, _| false),
                    surf_vel: None,
                },
                mods,
                rho,
                floats,
            })
        }
        "deck" => {
            let (cx, cz, r, hh, vx, vz, w) = (num("x"), num("z"), num("r"), num("h"), num("vx"), num("vz"), num("w"));
            let sv = move |_: f64, _: f64| Some(Surf { vx, vz, w, cx, cz });
            f(&Env {
                ground: Ground {
                    ground_y: &move |x, z| if m::hypot2(x - cx, z - cz) < r { hh } else { -500.0 },
                    water: Some(&|_, _| false),
                    surf_vel: Some(&sv),
                },
                mods,
                rho,
                floats,
            })
        }
        k => panic!("env {k}"),
    }
}

#[test]
fn one_step_from_every_recorded_state() {
    let g = Golden::load("air/ch46fm.json");
    let (mut got, mut want) = (vec![], vec![]);
    let (mut n, mut bad) = (0, vec![]);
    let mut worst: Vec<(f64, String)> = vec![];
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        let name = case["name"].as_str().unwrap();
        for (k, st) in steps.iter().enumerate() {
            n += 1;
            let mut c = load(&st["before"]);
            let ctl = ctl_of(&st["ctl"]);
            let ret = with_env(&st["env"], |env| c.step(f64_of(&st["dt"]), &ctl, env));
            let w = load(&st["after"]);
            let at = format!("{name}#{k}");
            let (gn, wn) = (nums(&c), nums(&w));
            if gn.iter().map(|x| &x.0).ne(wn.iter().map(|x| &x.0)) {
                bad.push(format!("{at}: fields differ"));
                continue;
            }
            for ((kk, x), (_, y)) in gn.iter().zip(&wn) {
                got.push(*x);
                want.push(*y);
                if !Tol::DEFAULT.ok(*x, *y) {
                    worst.push(((x - y).abs() / x.abs().max(y.abs()), format!("{at} {kk}")));
                }
            }
            let flags = |c: &Ch46| {
                (
                    c.landed,
                    c.dead,
                    c.eng.map(|e| (e.on, e.ok, e.lit)),
                    c.body.landed,
                    c.body.wet,
                    c.body.obstructed,
                    c.body.was_down,
                    c.body.touch.is_some(),
                )
            };
            if flags(&c) != flags(&w) {
                bad.push(format!("{at}: flags {:?} want {:?}", flags(&c), flags(&w)));
            }
            let wev: Vec<&str> = st["events"].as_array().unwrap().iter().map(|e| e.as_str().unwrap()).collect();
            if c.events != wev || ret.unwrap_or("") != st["ret"].as_str().unwrap() {
                bad.push(format!("{at}: events {:?} want {wev:?}", c.events));
            }
        }
    }
    worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for w in worst.iter().take(10) {
        println!("  outside: {:.3e} {}", w.0, w.1);
    }
    for x in bad.iter().take(10) {
        println!("  BAD {x}");
    }
    println!("{n} recorded steps");
    let st = compare("CH-46 one-step states", &got, &want, Tol::DEFAULT);
    assert!(bad.is_empty(), "{} records differ in flags / events\n{}", bad.len(), st.summary());
    st.assert_ok();
}

#[test]
fn rotor_body_and_pilot_pure() {
    let g = Golden::load("air/ch46fm.json");
    let c = g.case("pure");
    let (inp, out) = (&c["input"], &c["output"]);
    let pts: Vec<Vec<f64>> = inp["ctlcmu"].as_array().unwrap().iter().map(f64s).collect();
    let got: Vec<f64> = pts.iter().map(|p| inflow_target(p[0], p[1], p[2])).collect();
    compare("rotor inflowTarget", &got, &f64s(&out["inflow"]), Tol::DEFAULT).assert_ok();
    let got: Vec<f64> = pts.iter().map(|p| vrs_level(p[0], p[1], p[2])).collect();
    compare("rotor vrsLevel", &got, &f64s(&out["vrs"]), Tol::DEFAULT).assert_ok();
    let (mut got, mut want) = (vec![], vec![]);
    for (a, w) in inp["yprs"].as_array().unwrap().iter().zip(out["ypr"].as_array().unwrap()) {
        let a = f64s(a);
        got.extend(q_from_ypr(a[0], a[1], a[2]));
        want.extend(f64s(w));
    }
    for q in out["quats"].as_array().unwrap() {
        let qq = f64s(&q["q"]);
        let qa = [qq[0], qq[1], qq[2], qq[3]];
        let at = attitude(qa);
        got.extend([at.yaw, at.pitch, at.roll]);
        want.extend([f64_of(&q["att"]["yaw"]), f64_of(&q["att"]["pitch"]), f64_of(&q["att"]["roll"])]);
        got.extend(qnorm(qa.map(|x| x * 1.3)));
        want.extend(f64s(&q["norm"]));
    }
    compare("rb qFromYPR / attitude / qnorm", &got, &want, Tol::DEFAULT).assert_ok();
    let got: Vec<f64> = inp["hyp"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            let a = f64s(a);
            hypot4(a[0], a[1], a[2], a[3])
        })
        .collect();
    compare("Math.hypot (4 args)", &got, &f64s(&out["hypot4"]), Tol::EXACT).assert_ok();
    // the AI pilot
    let (mut got, mut want) = (vec![], vec![]);
    for call in out["pilot"].as_array().unwrap() {
        let s = &call["st"];
        let n = |k: &str| f64_of(&s[k]);
        let st = State {
            yaw: n("yaw"),
            pitch: n("pitch"),
            roll: n("roll"),
            vx: n("vx"),
            vy: n("vy"),
            vz: n("vz"),
            vf: n("vf"),
            vr: n("vr"),
            p: n("p"),
            q: n("q"),
            r: n("r"),
            x: n("x"),
            y: n("y"),
            z: n("z"),
        };
        let cm = &call["cmd"];
        let cmd = Cmd {
            vx: opt(&cm["vx"]),
            vz: opt(&cm["vz"]),
            vy: opt(&cm["vy"]),
            hdg: opt(&cm["hdg"]),
            ax: opt(&cm["ax"]),
            az: opt(&cm["az"]),
            tilt: opt(&cm["tilt"]),
            coll_fix: opt(&cm["collFix"]),
            kv: opt(&cm["kv"]),
            a_max: opt(&cm["aMax"]),
            pitch: opt(&cm["pitch"]),
            roll: opt(&cm["roll"]),
        };
        let bf = &call["before"];
        let mut p = Pilot::new(CH46_PILOT);
        let i = &bf["i"];
        p.i = Integrators {
            lon: f64_of(&i["lon"]),
            lat: f64_of(&i["lat"]),
            ped: f64_of(&i["ped"]),
            coll: f64_of(&i["coll"]),
            th: f64_of(&i["th"]),
            ph: f64_of(&i["ph"]),
        };
        p.ctl = Stick {
            coll: f64_of(&bf["ctl"]["coll"]),
            lon: f64_of(&bf["ctl"]["lon"]),
            lat: f64_of(&bf["ctl"]["lat"]),
            ped: f64_of(&bf["ctl"]["ped"]),
        };
        p.th_t = f64_of(&bf["thT"]);
        p.ph_t = f64_of(&bf["phT"]);
        let r = p.step(&st, f64_of(&call["dt"]), &cmd);
        let af = &call["after"];
        got.extend([
            r.coll, r.lon, r.lat, r.ped, p.i.lon, p.i.lat, p.i.ped, p.i.coll, p.i.th, p.i.ph, p.th_t, p.ph_t, p.r_t,
        ]);
        let ai = &af["i"];
        want.extend([
            f64_of(&af["ctl"]["coll"]),
            f64_of(&af["ctl"]["lon"]),
            f64_of(&af["ctl"]["lat"]),
            f64_of(&af["ctl"]["ped"]),
            f64_of(&ai["lon"]),
            f64_of(&ai["lat"]),
            f64_of(&ai["ped"]),
            f64_of(&ai["coll"]),
            f64_of(&ai["th"]),
            f64_of(&ai["ph"]),
            f64_of(&af["thT"]),
            f64_of(&af["phT"]),
            f64_of(&af["rT"]),
        ]);
    }
    compare("rotary pilot step", &got, &want, Tol::DEFAULT).assert_ok();
}
