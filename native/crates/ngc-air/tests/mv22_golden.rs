//! ngc-air's MV-22B and its tilt-rotor pilot against the JS: native/golden/air/mv22fm.json (exporter
//! tools/golden/air/mv22fm.mjs). One frame step from each recorded state; one pilot call from each recorded state.
//! `cargo test -p ngc-air --test mv22_golden -- --nocapture`

mod rotary_common;

use ngc_air::rotary::mv22::{Ctl, Env, Mods, Mv22};
use ngc_air::rotary::pilot::State;
use ngc_air::rotary::tiltpilot::{TiltCmd, TiltCtl, TiltI, TiltPilot, nac_for};
use ngc_golden::{Golden, Tol, Value, compare, f64_of};
use rotary_common::*;

fn mods_of(m: &Value) -> Option<Mods> {
    if m.is_null() {
        return None;
    }
    Some(Mods {
        sas_ok: m["sasOk"].as_bool(),
        lift_r: opt(&m["liftR"]),
        lift_l: opt(&m["liftL"]),
        eng: [m["eng0"].as_bool(), m["eng1"].as_bool()],
    })
}
fn load(s: &Value) -> Mv22 {
    let mut c = Mv22::new(9.81);
    let n = |k: &str| f64_of(&s[k]);
    c.payload = n("payload");
    c.fuel_kg = n("fuelKg");
    c.omega = n("omega");
    for (i, e) in s["eng"].as_array().unwrap().iter().enumerate() {
        c.eng[i].ok = b(&e["ok"]);
        c.eng[i].n1 = f64_of(&e["n1"]);
        c.eng[i].p = f64_of(&e["p"]);
    }
    c.nac = n("nac");
    c.nac_cmd = n("nacCmd");
    c.gear = n("gear");
    c.gear_cmd = n("gearCmd");
    c.flap = n("flap");
    c.c.tcl = f64_of(&s["c"]["tcl"]);
    c.c.lon = f64_of(&s["c"]["lon"]);
    c.c.lat = f64_of(&s["c"]["lat"]);
    c.c.ped = f64_of(&s["c"]["ped"]);
    c.ias = n("ias");
    c.alpha = n("alpha");
    c.beta = n("beta");
    c.agl = n("agl");
    c.landed = b(&s["landed"]);
    c.power = n("power");
    c.torque = n("torque");
    c.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "collision" => Some("collision"),
        "crash" => Some("crash"),
        "water" => Some("water"),
        "rollover" => Some("rollover"),
        "belly" => Some("belly"),
        "proprotor strike" => Some("proprotor strike"),
        d => panic!("dead {d}"),
    };
    c.rho = n("rho");
    c.wing_l = n("wingL");
    c.download = n("download");
    c.rpm_cmd = n("rpmCmd");
    c.k_h = n("kH");
    c.th_gov = n("thGov");
    c.th75 = opt(&s["th75"]);
    c.os_i = opt(&s["osI"]);
    c.gov_i = opt(&s["govI"]);
    c.live = opt(&s["live"]);
    c.mods = mods_of(&s["mods"]);
    load_rotor(&mut c.r_r, &s["rR"]);
    load_rotor(&mut c.r_l, &s["rL"]);
    load_body(&mut c.body, &s["body"]);
    c
}
fn nums(c: &Mv22) -> Vec<(String, f64)> {
    let mut v: Vec<(String, f64)> = vec![];
    for (k, x) in [
        ("omega", c.omega),
        ("nac", c.nac),
        ("nacCmd", c.nac_cmd),
        ("gear", c.gear),
        ("flap", c.flap),
        ("c.tcl", c.c.tcl),
        ("c.lon", c.c.lon),
        ("c.lat", c.c.lat),
        ("c.ped", c.c.ped),
        ("ias", c.ias),
        ("alpha", c.alpha),
        ("beta", c.beta),
        ("agl", c.agl),
        ("power", c.power),
        ("torque", c.torque),
        ("rho", c.rho),
        ("wingL", c.wing_l),
        ("download", c.download),
        ("rpmCmd", c.rpm_cmd),
        ("kH", c.k_h),
        ("thGov", c.th_gov),
    ] {
        v.push((k.into(), x));
    }
    for (k, x) in [("th75", c.th75), ("osI", c.os_i), ("govI", c.gov_i), ("live", c.live)] {
        if let Some(x) = x {
            v.push((k.into(), x));
        }
    }
    for (i, e) in c.eng.iter().enumerate() {
        v.push((format!("eng{i}.n1"), e.n1));
        v.push((format!("eng{i}.p"), e.p));
    }
    rotor_nums("rR", &c.r_r, &mut v);
    rotor_nums("rL", &c.r_l, &mut v);
    body_nums(&c.body, &mut v);
    v
}
fn ctl_of(c: &Value) -> Ctl {
    Ctl {
        tcl: opt(&c["tcl"]),
        lon: opt(&c["lon"]),
        lat: opt(&c["lat"]),
        ped: opt(&c["ped"]),
        nac: opt(&c["nac"]),
        gear: opt(&c["gear"]),
        flap: opt(&c["flap"]),
        eng: [c["eng0"].as_bool(), c["eng1"].as_bool()],
        rotor_brake: c["rotorBrake"].as_bool().unwrap_or(false),
    }
}

#[test]
fn one_step_from_every_recorded_state() {
    let g = Golden::load("air/mv22fm.json");
    let (mut got, mut want, mut bad) = (vec![], vec![], vec![]);
    let mut n = 0;
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        for (k, st) in steps.iter().enumerate() {
            n += 1;
            let at = format!("{}#{k}", case["name"]);
            let mut c = load(&st["before"]);
            let ctl = ctl_of(&st["ctl"]);
            let d = &st["env"];
            let ret = with_ground(d, |gr| {
                let env = Env {
                    ground: Ground { ground_y: gr.ground_y, water: gr.water, surf_vel: gr.surf_vel },
                    mods: mods_of(&d["mods"]),
                    rho: opt(&d["rho"]),
                    floats: d["floats"].as_bool().unwrap_or(false),
                };
                c.step(f64_of(&st["dt"]), &ctl, &env)
            });
            let w = load(&st["after"]);
            let (gn, wn) = (nums(&c), nums(&w));
            if gn.iter().map(|x| &x.0).ne(wn.iter().map(|x| &x.0)) {
                bad.push(format!("{at}: fields"));
                continue;
            }
            got.extend(gn.iter().map(|x| x.1));
            want.extend(wn.iter().map(|x| x.1));
            let flags = |c: &Mv22| (c.landed, c.dead, c.eng.map(|e| e.ok), body_flags(&c.body));
            let wev: Vec<&str> = st["events"].as_array().unwrap().iter().map(|e| e.as_str().unwrap()).collect();
            if flags(&c) != flags(&w) || c.events != wev || ret.unwrap_or("") != st["ret"].as_str().unwrap() {
                bad.push(format!("{at}: {:?} {:?} want {:?} {wev:?}", flags(&c), c.events, flags(&w)));
            }
        }
    }
    for x in bad.iter().take(10) {
        println!("  BAD {x}");
    }
    println!("{n} recorded steps");
    let st = compare("MV-22 one-step states", &got, &want, Tol::DEFAULT);
    assert!(bad.is_empty(), "{}", st.summary());
    st.assert_ok();
}
use ngc_air::rotary::rb::Ground;

#[test]
fn pure_and_pilot() {
    let g = Golden::load("air/mv22fm.json");
    let out = &g.case("pure")["output"];
    let (mut got, mut want) = (vec![], vec![]);
    for v in out["vstall"].as_array().unwrap() {
        let mut s = Mv22::new(9.81);
        s.payload = f64_of(&v["pl"]);
        s.rho = f64_of(&v["rho"]);
        got.push(s.v_stall());
        want.push(f64_of(&v["vStall"]));
        for (n, c) in [0.0, 30.0, 60.0, 75.0, 80.0, 95.0, 100.0].iter().zip(v["cor"].as_array().unwrap()) {
            let r = s.corridor(*n);
            got.extend([r.min, r.max]);
            want.extend([f64_of(&c["min"]), f64_of(&c["max"])]);
        }
    }
    for (kt, w) in
        [0.0, 50.0, 100.0, 150.0, 170.0, 185.0, 195.0, 205.0, 250.0].iter().zip(out["nacFor"].as_array().unwrap())
    {
        got.extend([nac_for(*kt, 150.0), nac_for(*kt, 120.0)]);
        want.extend([f64_of(&w[0]), f64_of(&w[1])]);
    }
    compare("vStall / corridor / nacFor", &got, &want, Tol::DEFAULT).assert_ok();
    let (mut got, mut want) = (vec![], vec![]);
    for call in out["pilot"].as_array().unwrap() {
        let sim = load(&call["sim"]);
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
        let c = &call["cmd"];
        let cmd = TiltCmd {
            vx: opt(&c["vx"]),
            vz: opt(&c["vz"]),
            vy: opt(&c["vy"]),
            hdg: opt(&c["hdg"]),
            ax: opt(&c["ax"]),
            az: opt(&c["az"]),
            nac: opt(&c["nac"]),
            pitch: opt(&c["pitch"]),
            coll_fix: opt(&c["collFix"]),
            gear: opt(&c["gear"]),
            agl: opt(&c["agl"]),
        };
        let mut p = TiltPilot::new(ngc_air::rotary::mv22::MV22_PILOT);
        let ld = |s: &Value| -> (TiltI, TiltCtl, [f64; 4]) {
            let i = &s["i"];
            let ct = &s["ctl"];
            let f = |v: &Value, k: &str| f64_of(&v[k]);
            (
                TiltI {
                    lon: f(i, "lon"),
                    lat: f(i, "lat"),
                    ped: f(i, "ped"),
                    tcl: f(i, "tcl"),
                    th: f(i, "th"),
                    ph: f(i, "ph"),
                    aoa: f(i, "aoa"),
                    tcl_a: f(i, "tclA"),
                },
                TiltCtl {
                    tcl: f(ct, "tcl"),
                    lon: f(ct, "lon"),
                    lat: f(ct, "lat"),
                    ped: f(ct, "ped"),
                    nac: f(ct, "nac"),
                    gear: f(ct, "gear"),
                    flap: f(ct, "flap"),
                },
                [f(s, "thT"), f(s, "phT"), f(s, "nacT"), f(s, "k")],
            )
        };
        let (i0, c0, x0) = ld(&call["before"]);
        p.i = i0;
        p.ctl = c0;
        [p.th_t, p.ph_t, p.nac_t, p.k] = x0;
        let r = p.step(&st, f64_of(&call["dt"]), &cmd, &sim);
        let (i1, c1, x1) = ld(&call["after"]);
        let flat = |i: TiltI, c: TiltCtl, x: [f64; 4]| {
            vec![
                i.lon, i.lat, i.ped, i.tcl, i.th, i.ph, i.aoa, i.tcl_a, c.tcl, c.lon, c.lat, c.ped, c.nac, c.gear,
                c.flap, x[0], x[1], x[2], x[3],
            ]
        };
        got.extend(flat(p.i, r, [p.th_t, p.ph_t, p.nac_t, p.k]));
        want.extend(flat(i1, c1, x1));
    }
    compare("tilt-rotor pilot step", &got, &want, Tol::DEFAULT).assert_ok();
}
