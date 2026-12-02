//! ngc-air's UH-1H against the JS: native/golden/air/hueyfm.json (exporter: tools/golden/air/hueyfm.mjs).
//! Every record is ONE frame step from a recorded JS state. Run with `cargo test -p ngc-air -- --nocapture`.

use ngc_air::SurfVel;
use ngc_air::huey::{Applied, Ctl, Dead, Env, HueySim, Mods, inflow_target, uh1h, vrs_level};
use ngc_core::jsmath;
use ngc_core::three::{Quaternion, Vector3};
use ngc_golden::{Golden, Tol, Value, compare, f64_of, f64s};

fn vec3(v: &Value) -> Vector3 {
    let a = f64s(v);
    Vector3::new(a[0], a[1], a[2])
}
fn opt(v: &Value) -> Option<f64> {
    if v.is_null() { None } else { Some(f64_of(v)) }
}
fn b(v: &Value) -> bool {
    v.as_bool().unwrap_or_else(|| panic!("expected a bool, found {v}"))
}

/// Restore a sim from a recorded JS state.
fn load(s: &Value, grav: f64) -> HueySim {
    let mut h = HueySim::new(grav);
    h.pos = vec3(&s["pos"]);
    h.vel = vec3(&s["vel"]);
    let q = f64s(&s["q"]);
    h.q = Quaternion::new(q[0], q[1], q[2], q[3]);
    h.w = vec3(&s["w"]);
    let n = |k: &str| f64_of(&s[k]);
    h.omega = n("omega");
    h.n1 = n("n1");
    h.n2 = n("n2");
    h.egt = n("egt");
    h.gas_p = n("gasP");
    h.q_eng = n("qEng");
    h.torque = n("torque");
    h.fuel_flow = n("fuelFlow");
    h.n1i = n("n1i");
    h.lit = n("lit");
    h.li = n("li");
    h.li_t = n("liT");
    h.tx = n("tx");
    h.ty = n("ty");
    h.bx = n("bx");
    h.by = n("by");
    h.ct = n("ct");
    h.thrust = n("thrust");
    h.q_rotor = n("qRotor");
    h.q_tail = n("qTail");
    h.tail_t = n("tailT");
    h.mu = n("mu");
    h.stall = n("stall");
    h.vrs = n("vrs");
    h.ge = n("ge");
    h.etl = n("etl");
    h.mast_bump = n("mastBump");
    h.coll = n("coll");
    h.agl = n("agl");
    h.contacts = n("contacts");
    h.vib = n("vib");
    h.ias = n("ias");
    h.slip = n("slip");
    h.nz = n("nz");
    h.alt = n("alt");
    h.fuel_kg = n("fuelKg");
    h.t = n("_t");
    let bb = |k: &str| b(&s[k]);
    h.run = bb("run");
    h.clutch = bb("clutch");
    h.starter = bb("starter");
    h.hung = bb("hung");
    h.landed = bb("landed");
    h.driven = bb("driven");
    h.engine = bb("engine");
    h.low_rpm = bb("lowRpm");
    h.settle = bb("settle");
    let o = |k: &str| opt(&s[k]);
    h.lc = o("lc");
    h.a_ret = o("aRet");
    h.tr_li = o("trLi");
    h.dn2 = o("dn2");
    h.n2p = o("n2p");
    h.hot_grip = o("hotGrip");
    h.hot_t = o("hotT");
    h.q_shaft = o("qShaft");
    h.nsum = o("_nsum");
    h.extra_mass = o("extraMass");
    h.tail_hit = s["tailHit"].as_bool();
    h.dead = match s["dead"].as_str().unwrap() {
        "" => None,
        "water" => Some(Dead::Water),
        "crash" => Some(Dead::Crash),
        "rotor" => Some(Dead::Rotor),
        d => panic!("dead {d}"),
    };
    let c = &s["c"];
    h.c = Applied { coll: f64_of(&c["coll"]), lon: f64_of(&c["lon"]), lat: f64_of(&c["lat"]), ped: f64_of(&c["ped"]) };
    for (i, p) in s["hslip"].as_array().unwrap().iter().enumerate() {
        let a = f64s(p);
        h.skid_slip[i] = [a[0], a[1]];
    }
    h.was_down = b(&s["wasDown"]);
    h
}

/// The numbers of a state, in a fixed order, with their names (for the report). Optional fields that are undefined
/// in the JS are skipped on both sides (their presence is checked separately).
fn numbers(h: &HueySim) -> Vec<(&'static str, f64)> {
    let mut v = vec![
        ("pos.x", h.pos.x),
        ("pos.y", h.pos.y),
        ("pos.z", h.pos.z),
        ("vel.x", h.vel.x),
        ("vel.y", h.vel.y),
        ("vel.z", h.vel.z),
        ("q.x", h.q.x),
        ("q.y", h.q.y),
        ("q.z", h.q.z),
        ("q.w", h.q.w),
        ("w.x", h.w.x),
        ("w.y", h.w.y),
        ("w.z", h.w.z),
        ("omega", h.omega),
        ("n1", h.n1),
        ("n2", h.n2),
        ("egt", h.egt),
        ("gasP", h.gas_p),
        ("qEng", h.q_eng),
        ("torque", h.torque),
        ("fuelFlow", h.fuel_flow),
        ("n1i", h.n1i),
        ("lit", h.lit),
        ("li", h.li),
        ("liT", h.li_t),
        ("tx", h.tx),
        ("ty", h.ty),
        ("bx", h.bx),
        ("by", h.by),
        ("ct", h.ct),
        ("thrust", h.thrust),
        ("qRotor", h.q_rotor),
        ("qTail", h.q_tail),
        ("tailT", h.tail_t),
        ("mu", h.mu),
        ("stall", h.stall),
        ("vrs", h.vrs),
        ("ge", h.ge),
        ("etl", h.etl),
        ("mastBump", h.mast_bump),
        ("coll", h.coll),
        ("agl", h.agl),
        ("contacts", h.contacts),
        ("vib", h.vib),
        ("ias", h.ias),
        ("slip", h.slip),
        ("nz", h.nz),
        ("alt", h.alt),
        ("fuelKg", h.fuel_kg),
        ("_t", h.t),
        ("c.coll", h.c.coll),
        ("c.lon", h.c.lon),
        ("c.lat", h.c.lat),
        ("c.ped", h.c.ped),
    ];
    for (k, x) in [
        ("lc", h.lc),
        ("aRet", h.a_ret),
        ("trLi", h.tr_li),
        ("dn2", h.dn2),
        ("n2p", h.n2p),
        ("hotGrip", h.hot_grip),
        ("hotT", h.hot_t),
        ("qShaft", h.q_shaft),
        ("_nsum", h.nsum),
        ("extraMass", h.extra_mass),
    ] {
        if let Some(x) = x {
            v.push((k, x));
        }
    }
    for (i, s) in h.skid_slip.iter().enumerate() {
        v.push((["slip0", "slip1", "slip2", "slip3", "slip4", "slip5"][i], s[0]));
        v.push((["slip0'", "slip1'", "slip2'", "slip3'", "slip4'", "slip5'"][i], s[1]));
    }
    v
}

fn ctl_of(c: &Value) -> Ctl {
    let d = Ctl::default();
    let num = |k: &str, def: f64| if c[k].is_null() { def } else { f64_of(&c[k]) };
    Ctl {
        coll: num("coll", d.coll),
        cx: num("cx", d.cx),
        cy: num("cy", d.cy),
        pedal: num("pedal", d.pedal),
        throttle: num("throttle", d.throttle),
        starter: c["starter"].as_bool().unwrap_or(false),
        starter_v: num("starterV", 1.0),
        gov_emer: c["gov"].as_str() == Some("EMER"),
        beep: num("beep", 0.0),
        fuel: c["fuel"].as_bool() != Some(false),
        quick: c["quick"].as_bool().unwrap_or(false),
    }
}
fn mods_of(m: &Value) -> Option<Mods> {
    if m.is_null() {
        return None;
    }
    Some(Mods {
        engine_ok: b(&m["engineOk"]),
        power: f64_of(&m["power"]),
        xmsn_ok: b(&m["xmsnOk"]),
        lift: f64_of(&m["lift"]),
        tail: f64_of(&m["tail"]),
        hyd: f64_of(&m["hyd"]),
        hyd_ok: b(&m["hydOk"]),
        skid_tol: if m["skidTol"].is_null() { 1.0 } else { f64_of(&m["skidTol"]) },
        vib: f64_of(&m["vib"]),
    })
}

/// Run `f` with the env an exporter's `desc` names.
fn with_env<R>(d: &Value, f: impl FnOnce(&Env) -> R) -> R {
    let mods = mods_of(&d["mods"]);
    let fuel = opt(&d["fuel"]);
    let num = |k: &str| f64_of(&d[k]);
    match d["kind"].as_str().unwrap() {
        "sea" => f(&Env { ground_y: &|_, _| -500.0, water: &|_, _| true, surf_vel: None, mods, fuel, ext: None }),
        "flat" => {
            let g = num("g");
            let wet = b(&d["water"]);
            f(&Env { ground_y: &move |_, _| g, water: &move |_, _| wet, surf_vel: None, mods, fuel, ext: None })
        }
        "slope" => {
            let (g0, sx, sz) = (num("g0"), num("sx"), num("sz"));
            let wet = b(&d["water"]);
            f(&Env {
                ground_y: &move |x, z| g0 + sx * x - sz * z,
                water: &move |_, _| wet,
                surf_vel: None,
                mods,
                fuel,
                ext: None,
            })
        }
        "deck" => {
            let (cx, cz, r, hh, vx, vz, w) = (num("x"), num("z"), num("r"), num("h"), num("vx"), num("vz"), num("w"));
            let sv = move |_: f64, _: f64| Some(SurfVel { vx, vy: 0.0, vz, w, cx, cz });
            f(&Env {
                ground_y: &move |x, z| if jsmath::hypot2(x - cx, z - cz) < r { hh } else { -500.0 },
                water: &|_, _| false,
                surf_vel: Some(&sv),
                mods,
                fuel,
                ext: None,
            })
        }
        "zone" => {
            let zn = ngc_world::zone();
            f(&Env {
                ground_y: &|x, z| zn.height(x, z),
                water: &|x, z| zn.height(x, z) < 0.0,
                surf_vel: None,
                mods,
                fuel,
                ext: None,
            })
        }
        k => panic!("env kind {k}"),
    }
}

#[test]
fn constants_match() {
    let g = Golden::load("air/hueyfm.json");
    let u = &g.doc["uh1h"];
    let want = |k: &str| f64_of(&u[k]);
    for (k, v) in [
        ("MASS_OP", uh1h::MASS_OP),
        ("FUEL_KG", uh1h::FUEL_KG),
        ("R", uh1h::R),
        ("SIGMA", uh1h::SIGMA),
        ("OMEGA", uh1h::OMEGA),
        ("COLL_MIN", uh1h::COLL_MIN),
        ("COLL_SPAN", uh1h::COLL_SPAN),
        ("TR_PITCH0", uh1h::TR_PITCH0),
        ("TR_PITCH_K", uh1h::TR_PITCH_K),
        ("P_MAX", uh1h::P_MAX),
        ("SFC", uh1h::SFC),
        ("SKID_Z", uh1h::SKID_Z),
    ] {
        assert_eq!(v.to_bits(), want(k).to_bits(), "UH1H.{k}");
    }
    assert_eq!(f64s(&u["TR_HUB"]), uh1h::TR_HUB.to_vec());
    assert_eq!(f64s(&u["HUB"]), uh1h::HUB.to_vec());
    assert_eq!(f64s(&u["I"]), uh1h::I.to_vec());
}

#[test]
fn inflow_and_vortex_ring() {
    let g = Golden::load("air/hueyfm.json");
    let c = g.case("inflow");
    let pts: Vec<Vec<f64>> = c["input"]["ctlcmu"].as_array().unwrap().iter().map(f64s).collect();
    let got: Vec<f64> = pts.iter().map(|p| inflow_target(p[0], p[1], p[2])).collect();
    compare("inflowTarget", &got, &f64s(&c["output"]["inflow"]), Tol::DEFAULT).assert_ok();
    let got: Vec<f64> = pts.iter().map(|p| vrs_level(p[0], p[1], p[2])).collect();
    compare("vrsLevel", &got, &f64s(&c["output"]["vrs"]), Tol::DEFAULT).assert_ok();
}

/// One frame step from every recorded state: every number of the state after it within 1e-9, every flag, the death,
/// the event list and the returned event identical.
#[test]
fn one_step_from_every_recorded_state() {
    let g = Golden::load("air/hueyfm.json");
    let (mut got_all, mut want_all) = (Vec::new(), Vec::new());
    let (mut records, mut flag_bad) = (0usize, Vec::new());
    let mut worst: Vec<(f64, String)> = Vec::new();
    for case in g.cases() {
        let Some(steps) = case["steps"].as_array() else { continue };
        let name = case["name"].as_str().unwrap();
        let grav = f64_of(&case["input"]["G"]);
        for (k, st) in steps.iter().enumerate() {
            records += 1;
            let mut h = load(&st["before"], grav);
            let ctl = ctl_of(&st["ctl"]);
            let dt = f64_of(&st["dt"]);
            let (ret, tw) = with_env(&st["env"], |env| {
                if st["axial"].is_object() {
                    let z = opt(&st["axial"]["z"]).unwrap_or(f64::INFINITY);
                    (None, Some(h.axial(dt, &ctl, env, f64_of(&st["axial"]["vc"]), z)))
                } else {
                    (h.step(dt, &ctl, env), None)
                }
            });
            let want = load(&st["after"], grav);
            let (gn, wn) = (numbers(&h), numbers(&want));
            let at = format!("{name}#{k}");
            if gn.len() != wn.len() {
                flag_bad.push(format!("{at}: optional fields differ"));
                continue;
            }
            let mut local_worst = (0.0f64, "");
            for ((kg, a), (kw, w)) in gn.iter().zip(&wn) {
                assert_eq!(kg, kw);
                got_all.push(*a);
                want_all.push(*w);
                if !Tol::DEFAULT.ok(*a, *w) {
                    let rel = (a - w).abs() / a.abs().max(w.abs());
                    if rel > local_worst.0 {
                        local_worst = (rel, kg);
                    }
                }
            }
            if local_worst.0 > 0.0 {
                worst.push((local_worst.0, format!("{at} {}", local_worst.1)));
            }
            if let Some(tw) = tw {
                got_all.push(tw);
                want_all.push(f64_of(&st["ret"]));
            }
            let flags = |s: &HueySim| {
                (
                    s.run, s.clutch, s.starter, s.hung, s.landed, s.driven, s.engine, s.low_rpm, s.settle, s.tail_hit,
                    s.dead, s.was_down,
                )
            };
            if flags(&h) != flags(&want) {
                flag_bad.push(format!("{at}: flags {:?} want {:?}", flags(&h), flags(&want)));
            }
            let evs: Vec<&str> = h.events.iter().map(|e| e.e.as_str()).collect();
            let wevs: Vec<&str> = st["events"].as_array().unwrap().iter().map(|e| e["e"].as_str().unwrap()).collect();
            if evs != wevs {
                flag_bad.push(format!("{at}: events {evs:?} want {wevs:?}"));
            }
            for (e, we) in h.events.iter().zip(st["events"].as_array().unwrap()) {
                if let Some(vy) = e.vy {
                    got_all.push(vy);
                    want_all.push(f64_of(&we["vy"]));
                    got_all.push(e.hs.unwrap());
                    want_all.push(f64_of(&we["hs"]));
                }
            }
            if tw.is_none() {
                let r = ret.map(|e| e.as_str()).unwrap_or("");
                if r != st["ret"].as_str().unwrap() {
                    flag_bad.push(format!("{at}: returned {r:?} want {}", st["ret"]));
                }
            }
        }
    }
    worst.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for w in worst.iter().take(12) {
        println!("  outside: {:.3e} {}", w.0, w.1);
    }
    for f in flag_bad.iter().take(20) {
        println!("  FLAG {f}");
    }
    println!("{records} recorded steps");
    let st = compare("huey one-step states", &got_all, &want_all, Tol::DEFAULT);
    assert!(flag_bad.is_empty(), "{} records with flags / events / dead differing", flag_bad.len());
    st.assert_ok();
}
