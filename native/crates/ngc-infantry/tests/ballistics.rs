use ngc_core::rng::Mulberry32;
use ngc_golden::{Golden, Tol, compare};
use ngc_infantry::ballistics as b;
use serde_json::{Value, json};
fn n(v: &Value) -> f64 {
    v.as_f64().expect("numeric input")
}
fn n_or(v: &Value, default: f64) -> f64 {
    v.as_f64().unwrap_or(default)
}
fn triple(v: &Value) -> [f64; 3] {
    [n(&v[0]), n(&v[1]), n(&v[2])]
}
fn round_value(r: &b::Round) -> Value {
    let mut v = json!({"key":r.key,"name":r.name,"cal":r.cal,"mass":r.mass,"cart":r.cart,"mv":r.mv,"mvSd":r.mv_sd,"model":r.model,"area":r.area,"bcSI":r.bc_si,"kCD":r.k_cd,"kG":r.k_g});
    let o = v.as_object_mut().unwrap();
    for (k, x) in
        [("bc", r.bc), ("cd", r.cd), ("pen", r.pen), ("dmg", r.dmg), ("maxRange", r.max_range), ("tracer", r.tracer)]
    {
        if let Some(x) = x {
            o.insert(k.into(), json!(x));
        }
    }
    if let Some(arm) = r.arm {
        o.insert("arm".into(), json!(arm));
    }
    if let Some(blast) = &r.blast {
        o.insert("blast".into(), json!({"r":blast.r,"rMax":blast.r_max,"armour":blast.armour}));
    }
    if r.explosive {
        o.insert("explosive".into(), json!(true));
    }
    v
}
fn parse_round(v: &Value) -> b::Round {
    if let Some(key) = v.as_str() {
        return b::round(key).clone();
    }
    b::Round {
        key: v["key"].as_str().unwrap().into(),
        name: v["name"].as_str().unwrap().into(),
        model: v["model"].as_str().unwrap().into(),
        cal: n(&v["cal"]),
        mass: n(&v["mass"]),
        cart: n(&v["cart"]),
        mv: n(&v["mv"]),
        mv_sd: n(&v["mvSd"]),
        bc: v["bc"].as_f64(),
        cd: v["cd"].as_f64(),
        pen: v["pen"].as_f64(),
        dmg: v["dmg"].as_f64(),
        max_range: v["maxRange"].as_f64(),
        tracer: v["tracer"].as_f64(),
        arm: v["arm"].as_array().map(|a| [n(&a[0]), n(&a[1])]),
        blast: v["blast"].as_object().map(|_| b::Blast {
            r: n(&v["blast"]["r"]),
            r_max: n(&v["blast"]["rMax"]),
            armour: n(&v["blast"]["armour"]),
        }),
        explosive: v["explosive"] == true,
        area: n(&v["area"]),
        bc_si: n(&v["bcSI"]),
        k_cd: n(&v["kCD"]),
        k_g: n(&v["kG"]),
    }
}
fn parse_projectile(v: &Value) -> b::Projectile {
    b::Projectile {
        round: parse_round(&v["round"]),
        x: n(&v["x"]),
        y: n(&v["y"]),
        z: n(&v["z"]),
        px: n(&v["px"]),
        py: n(&v["py"]),
        pz: n(&v["pz"]),
        ox: n(&v["ox"]),
        oy: n(&v["oy"]),
        oz: n(&v["oz"]),
        vx: n(&v["vx"]),
        vy: n(&v["vy"]),
        vz: n(&v["vz"]),
        v: n(&v["v"]),
        t: n(&v["t"]),
        dist: n(&v["dist"]),
        alive: v["alive"].as_bool().unwrap(),
        armed: v["armed"].as_bool().unwrap(),
        pens: v["pens"].as_u64().unwrap() as u32,
        rics: v["rics"].as_u64().unwrap() as u32,
        owner: v["owner"].as_u64(),
        side: v["side"].as_u64().unwrap() as u32,
        tracer: v["tracer"].as_bool().unwrap(),
        id: v["id"].as_u64().unwrap(),
        max_t: n(&v["maxT"]),
        arm_dist: n(&v["armDist"]),
    }
}
fn projectile(p: &b::Projectile) -> Value {
    json!({"round":round_value(&p.round),"x":p.x,"y":p.y,"z":p.z,"px":p.px,"py":p.py,"pz":p.pz,"ox":p.ox,"oy":p.oy,"oz":p.oz,"vx":p.vx,"vy":p.vy,"vz":p.vz,"v":p.v,"t":p.t,"dist":p.dist,"alive":p.alive,"armed":p.armed,"pens":p.pens,"rics":p.rics,"owner":p.owner,"side":p.side,"tracer":p.tracer,"id":p.id,"maxT":p.max_t,"armDist":p.arm_dist})
}
fn parse_atmos(v: &Value) -> b::Atmosphere {
    b::Atmosphere {
        t: n(&v["T"]),
        p: n(&v["p"]),
        rh: n(&v["rh"]),
        rho: n(&v["rho"]),
        c: n(&v["c"]),
        wind: triple(&v["wind"]),
        g: n(&v["g"]),
    }
}
fn atmosphere(v: &b::Atmosphere) -> Value {
    json!({"T":v.t,"p":v.p,"rh":v.rh,"rho":v.rho,"c":v.c,"wind":v.wind,"g":v.g})
}
fn trajectory_options(v: &Value) -> b::TrajectoryOptions {
    b::TrajectoryOptions {
        angle: n_or(&v["angle"], 0.0),
        sight_height: n_or(&v["sightHeight"], 0.0),
        mv: v["mv"].as_f64(),
        atmos: if v["atmos"].is_object() { parse_atmos(&v["atmos"]) } else { b::std_atmos() },
        x_max: n_or(&v["xMax"], 1000.0),
        every: n_or(&v["every"], 25.0),
        cross_wind: n_or(&v["crossWind"], 0.0),
        los_angle: n_or(&v["losAngle"], 0.0),
        h: n_or(&v["h"], 1.0 / 2000.0),
    }
}
fn range_options(v: &Value) -> b::RangeOptions {
    b::RangeOptions {
        mv: v["mv"].as_f64(),
        atmos: if v["atmos"].is_object() { parse_atmos(&v["atmos"]) } else { b::std_atmos() },
        h: n_or(&v["h"], 1.0 / 1000.0),
    }
}
fn info(v: Option<b::RangeInfo>) -> Value {
    v.map(|v| json!({"t":v.t,"v":v.v,"apex":v.apex,"angleImpact":v.angle_impact})).unwrap_or(json!({}))
}
fn tree(got: &Value, want: &Value, label: &str, values: &mut (Vec<f64>, Vec<f64>)) {
    match want {
        Value::Number(_) => {
            assert!(got.is_number(), "{label}: {got}");
            values.0.push(n(got));
            values.1.push(n(want));
        }
        Value::Array(array) => {
            let g = got.as_array().unwrap();
            assert_eq!(g.len(), array.len(), "{label}");
            for (i, (g, w)) in g.iter().zip(array).enumerate() {
                tree(g, w, &format!("{label}/{i}"), values);
            }
        }
        Value::Object(object) => {
            let g = got.as_object().unwrap();
            assert_eq!(g.keys().collect::<Vec<_>>(), object.keys().collect::<Vec<_>>(), "{label}");
            for (k, w) in object {
                tree(&g[k], w, &format!("{label}/{k}"), values);
            }
        }
        _ => assert_eq!(got, want, "{label}"),
    }
}
#[test]
fn every_ballistics_case_and_isolated_flight_step() {
    let (mut exact, mut approximate) = ((Vec::new(), Vec::new()), (Vec::new(), Vec::new()));
    let (mut cases, mut steps) = (0, 0);
    for case in Golden::load("infantry/ballistics.reference.json").cases() {
        let name = case["name"].as_str().unwrap();
        let i = &case["input"];
        let a = &i["args"];
        if let Some(sequence) = case["steps"].as_array() {
            for step in sequence {
                let mut p = parse_projectile(&step["state"]);
                b::step_projectile(&mut p, n(&step["input"]["dt"]), &parse_atmos(&i["atmos"]), 1.0 / 400.0);
                let mut values = (Vec::new(), Vec::new());
                tree(&projectile(&p), &step["next"], name, &mut values);
                let st = compare(name, &values.0, &values.1, Tol::EXACT);
                assert_eq!(st.bad, 0, "{}", st.summary());
                exact.0.extend(values.0);
                exact.1.extend(values.1);
                steps += 1;
            }
            cases += 1;
            continue;
        }
        let mut tol = Tol::DEFAULT;
        let got = match i["fn"].as_str() {
            Some("ROUNDS") => Value::Object(b::ROUNDS.iter().map(|r| (r.key.clone(), round_value(r))).collect()),
            Some("MATERIALS") => Value::Object(
                b::MATERIALS
                    .iter()
                    .map(|(k, m)| (k.clone(), json!({"res":m.res,"ricochet":m.ricochet,"keep":m.keep})))
                    .collect(),
            ),
            Some("cdStd") => {
                tol = Tol::EXACT;
                json!(b::cd_std(a[0].as_str().unwrap(), n(&a[1])))
            }
            Some("atmosphere") => {
                let o = &a[0];
                atmosphere(&b::atmosphere(
                    n_or(&o["T"], 15.0),
                    n_or(&o["p"], 1013.25),
                    n_or(&o["rh"], 0.5),
                    n_or(&o["alt"], 0.0),
                    o["wind"].as_array().map(|_| triple(&o["wind"])).unwrap_or([0.0; 3]),
                    n_or(&o["g"], b::G0),
                ))
            }
            Some("createProjectile") => {
                tol = Tol::EXACT;
                projectile(&b::create_projectile(
                    &parse_round(&a[0]),
                    [n(&a[1]), n(&a[2]), n(&a[3])],
                    [n(&a[4]), n(&a[5]), n(&a[6])],
                    a[7].as_f64(),
                    b::ProjectileOptions::default(),
                ))
            }
            Some("trajectory") => json!(
                b::trajectory(&parse_round(&a[0]), &trajectory_options(&a[1]))
                    .iter()
                    .map(|s| json!({"x":s.x,"y":s.y,"v":s.v,"E":s.energy,"t":s.t,"drift":s.drift}))
                    .collect::<Vec<_>>()
            ),
            Some("zeroAngle") => json!(b::zero_angle(&parse_round(&a[0]), n(&a[1]), &trajectory_options(&a[2]))),
            Some("elevationFor") => json!(b::elevation_for(&parse_round(&a[0]), n(&a[1]), &range_options(&a[2]))),
            Some("groundRange") => {
                let (range, information) = b::ground_range(&parse_round(&a[0]), n(&a[1]), &range_options(&a[2]));
                json!({"range":range,"info":info(information)})
            }
            Some("maxRange") => {
                let (range, angle) = b::max_range(&parse_round(&a[0]), &range_options(&a[1]));
                json!({"range":range,"angle":angle})
            }
            Some("energy") => {
                tol = Tol::EXACT;
                json!(b::energy(&parse_round(&a[0]), n(&a[1])))
            }
            Some("penetration") => {
                tol = Tol::EXACT;
                json!(b::penetration(&parse_round(&a[0]), n(&a[1]), b::material(a[2].as_str().unwrap())))
            }
            Some("makeHitInfo") => {
                let h = b::make_hit_info(
                    &parse_projectile(&a[0]),
                    a[1].as_str().unwrap(),
                    [n(&a[2]), n(&a[3]), n(&a[4])],
                    b::HitExtra::default(),
                );
                json!({"kind":h.kind,"round":h.round,"name":h.name,"calibre":h.calibre,"velocity":h.velocity,"dmg":h.dmg,"dir":h.dir,"point":h.point,"range":h.range,"part":h.part,"armour":[],"stopped":h.stopped,"tracer":h.tracer,"ownerId":h.owner_id,"side":h.side,"time":h.time})
            }
            Some("explosionInfo") => {
                tol = Tol::EXACT;
                let h = b::explosion_info(&parse_projectile(&a[0]), [n(&a[1]), n(&a[2]), n(&a[3])]);
                json!({"kind":h.kind,"round":h.round,"name":h.name,"point":h.point,"dud":h.dud,"radius":h.radius,"radiusMax":h.radius_max,"armourDamage":h.armour_damage,"ownerId":h.owner_id,"side":h.side})
            }
            Some("mulberry32") | Some("rngSeeded") => {
                tol = Tol::EXACT;
                let mut rng = Mulberry32::new(a[0].as_u64().unwrap() as u32);
                json!((0..a[1].as_u64().unwrap()).map(|_| rng.next_f64()).collect::<Vec<_>>())
            }
            None => {
                let mut p = parse_projectile(&i["projectile"]);
                let mut cursor = i["rng"].as_u64().unwrap() as u32;
                let mut rng = Mulberry32::new(cursor);
                let impact = b::impact(
                    &mut p,
                    triple(&i["normal"]),
                    b::material(i["material"].as_str().unwrap()),
                    n(&i["thickness"]),
                    &mut || {
                        cursor = cursor.wrapping_add(0x6D2B79F5);
                        rng.next_f64()
                    },
                );
                json!({"result":{"result":impact.result,"v0":impact.v0,"v1":impact.v1,"grazing":impact.grazing},"projectile":projectile(&p),"rng":cursor})
            }
            Some(other) => panic!("unreplayed ballistics operation {other}"),
        };
        let mut values = (Vec::new(), Vec::new());
        tree(&got, &case["output"], name, &mut values);
        let st = compare(name, &values.0, &values.1, tol);
        assert_eq!(st.bad, 0, "{}", st.summary());
        if tol.rel == 0.0 {
            exact.0.extend(values.0);
            exact.1.extend(values.1);
        } else {
            approximate.0.extend(values.0);
            approximate.1.extend(values.1);
        }
        cases += 1;
    }
    assert_eq!((cases, steps), (245, 35));
    for (label, values, tol) in
        [("ballistics arithmetic", exact, Tol::EXACT), ("ballistics transcendental", approximate, Tol::DEFAULT)]
    {
        let st = compare(label, &values.0, &values.1, tol);
        println!("{}", st.summary());
        st.assert_ok();
    }
}
