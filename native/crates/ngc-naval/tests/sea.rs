//! ngc-naval's sea against the JS: native/golden/naval/sea.json (exporter tools/golden/naval/sea.mjs).
//! seamotion.js (tables, makeSea, the live sea's scripts, ship motion one step from each recorded state, shipPointY /
//! VY), seaweather.js, seavisibility.js, seasurface.js updateSeaUniforms.
//! `cargo test -p ngc-naval --test sea -- --nocapture`

use ngc_golden::{Acc, Golden, Tol, Value, f64_of, f64s};
use ngc_naval::seamotion::*;
use ngc_naval::seasurface::*;
use ngc_naval::seavisibility::underwater_visibility;
use ngc_naval::seaweather::SeaWeather;

fn golden() -> Golden {
    Golden::load("naval/sea.json")
}
fn num(v: &Value) -> f64 {
    f64_of(v)
}
fn name_str(n: &'static str) -> String {
    n.to_string()
}

/// Load a JS sea dump (`seaDump`) as a [`Sea`].
fn sea_of(d: &Value) -> Sea {
    let all: Vec<Comp> = d["all"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Comp {
            i: c["i"].as_u64().unwrap() as usize,
            u: num(&c["u"]),
            th: num(&c["th"]),
            ph0: num(&c["ph0"]),
            ph: num(&c["ph"]),
            w: num(&c["w"]),
            k: num(&c["k"]),
            kg: num(&c["kg"]),
            a: num(&c["a"]),
            dir: num(&c["dir"]),
            dx: num(&c["dx"]),
            dz: num(&c["dz"]),
        })
        .collect();
    let live = d["live"].as_u64().unwrap() as usize;
    assert!(live == 0 || live == all.len());
    let name = SEA_STATES.iter().map(|r| r.name).find(|n| *n == d["name"].as_str().unwrap()).unwrap_or("");
    Sea {
        ss: num(&d["ss"]),
        hs: num(&d["hs"]),
        tp: num(&d["tp"]),
        name,
        dir: num(&d["dir"]),
        n: d["n"].as_u64().unwrap() as usize,
        all,
        live: live > 0,
        t: num(&d["t"]),
    }
}

/// Compare a sea with a JS dump.
fn cmp_sea(acc: &mut Acc, accx: &mut Acc, s: &Sea, d: &Value, at: &str) {
    accx.num(s.ss, num(&d["ss"]), || format!("{at}.ss"));
    accx.num(s.hs, num(&d["hs"]), || format!("{at}.hs"));
    accx.num(s.tp, num(&d["tp"]), || format!("{at}.tp"));
    accx.eq(name_str(s.name), d["name"].as_str().unwrap().to_string(), || format!("{at}.name"));
    accx.num(s.dir, num(&d["dir"]), || format!("{at}.dir"));
    accx.num(s.t, num(&d["t"]), || format!("{at}.t"));
    accx.eq(s.comps().len() as u64, d["live"].as_u64().unwrap(), || format!("{at}.live"));
    let all = d["all"].as_array().unwrap();
    accx.eq(s.all.len(), all.len(), || format!("{at}.all.len"));
    for (j, (c, w)) in s.all.iter().zip(all).enumerate() {
        accx.eq(c.i as u64, w["i"].as_u64().unwrap(), || format!("{at}.c{j}.i"));
        // the draws and the clock: exact arithmetic
        for (k, g) in [
            ("u", c.u),
            ("th", c.th),
            ("ph0", c.ph0),
            ("ph", c.ph),
            ("w", c.w),
            ("k", c.k),
            ("kg", c.kg),
            ("dir", c.dir),
        ] {
            accx.num(g, num(&w[k]), || format!("{at}.c{j}.{k}"));
        }
        // downstream of sin / cos / exp / pow
        for (k, g) in [("a", c.a), ("dx", c.dx), ("dz", c.dz)] {
            acc.num(g, num(&w[k]), || format!("{at}.c{j}.{k}"));
        }
    }
}

#[test]
fn tables_rows_spectrum() {
    let g = golden();
    let c = g.case("tables");
    let o = &c["output"];
    let mut ex = Acc::new("sea tables / seaRow (EXACT)", Tol::EXACT);
    let mut acc = Acc::new("spectrum (Tol::DEFAULT)", Tol::DEFAULT);
    for (i, r) in o["SEA_STATES"].as_array().unwrap().iter().enumerate() {
        let s = SEA_STATES[i];
        ex.num(s.ss, num(&r["ss"]), || format!("SEA_STATES[{i}].ss"));
        ex.num(s.hs, num(&r["hs"]), || format!("SEA_STATES[{i}].hs"));
        ex.num(s.tp, num(&r["tp"]), || format!("SEA_STATES[{i}].tp"));
        ex.eq(s.name, r["name"].as_str().unwrap(), || format!("SEA_STATES[{i}].name"));
    }
    let ships = o["SHIPS"].as_object().unwrap();
    // (serde_json sorts an object's keys: the set is compared, not the order)
    let mut names: Vec<String> = SHIPS.iter().map(|(n, _)| n.to_string()).collect();
    names.sort();
    ex.eq(ships.keys().cloned().collect::<Vec<_>>(), names, || "SHIPS keys".into());
    for (n, p) in SHIPS {
        let w = &ships[n];
        for (k, v) in [
            ("L", p.L),
            ("B", p.B),
            ("T", p.T),
            ("TnH", p.TnH),
            ("TnP", p.TnP),
            ("TnR", p.TnR),
            ("zH", p.zH),
            ("zP", p.zP),
            ("zR", p.zR),
            ("kh", p.kh),
            ("scale", p.scale),
        ] {
            ex.num(v, num(&w[k]), || format!("SHIPS.{n}.{k}"));
        }
    }
    ex.num(SEA_GAME_SCALE, num(&o["SEA_GAME_SCALE"]), || "SEA_GAME_SCALE".into());
    for (i, r) in o["rows"].as_array().unwrap().iter().enumerate() {
        let s = sea_row(num(&r["ss"]));
        ex.num(s.hs, num(&r["out"]["hs"]), || format!("row{i}.hs"));
        ex.num(s.tp, num(&r["out"]["tp"]), || format!("row{i}.tp"));
        ex.eq(s.name, r["out"]["name"].as_str().unwrap(), || format!("row{i}.name"));
    }
    for (i, r) in o["specs"].as_array().unwrap().iter().enumerate() {
        let a = f64s(r);
        acc.num(spectrum(a[0], a[1], a[2]), a[3], || format!("spec{i}"));
    }
    assert!(ex.report() & acc.report());
}

#[test]
fn make_sea_cases() {
    let g = golden();
    let mut acc = Acc::new("makeSea: amplitudes and directions (Tol::DEFAULT)", Tol::DEFAULT);
    let mut ex = Acc::new("makeSea: draws, frequencies, phases (EXACT)", Tol::EXACT);
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("make-")) {
        let a = c["input"]["args"].as_array().unwrap();
        let s = make_sea(num(&a[0]), num(&a[1]), num(&a[2]), a[3].as_u64().unwrap() as usize, a[4].as_bool().unwrap());
        cmp_sea(&mut acc, &mut ex, &s, &c["output"], c["name"].as_str().unwrap());
    }
    assert!(ex.report() & acc.report());
}

#[test]
fn live_sea_scripts() {
    let g = golden();
    let mut acc = Acc::new(
        "live sea scripts: retune amplitudes / directions, elevations and slopes (Tol::DEFAULT)",
        Tol::DEFAULT,
    );
    let mut ex = Acc::new("live sea scripts: the clock, the draws, retune's frequencies (EXACT)", Tol::EXACT);
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("sea-")) {
        let name = c["name"].as_str().unwrap();
        let a = f64s(&c["input"]["args"]);
        let mut s = make_sea(a[0], a[1], a[2], 14, true);
        for (i, op) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{i}");
            match op["op"].as_str().unwrap() {
                "advance" => {
                    advance_sea(&mut s, num(&op["dt"]));
                    ex.num(s.t, num(&op["t"]), || format!("{at}.t"));
                    for (j, w) in f64s(&op["ph"]).iter().enumerate() {
                        ex.num(s.all[j].ph, *w, || format!("{at}.ph{j}"));
                    }
                }
                "retune" => {
                    let dir = if op["dir"].is_null() { s.dir } else { num(&op["dir"]) };
                    retune_sea(&mut s, num(&op["ss"]), dir);
                    cmp_sea(&mut acc, &mut ex, &s, &op["sea"], &at);
                }
                "elev" => {
                    let (x, z) = (num(&op["x"]), num(&op["z"]));
                    if op["slope"].as_bool().unwrap() {
                        let o = sea_elevation_slope(&s, x, z);
                        acc.num(o.e, num(&op["e"]), || format!("{at}.e"));
                        acc.num(o.e, num(&op["out"]["e"]), || format!("{at}.out.e"));
                        acc.num(o.sx, num(&op["out"]["sx"]), || format!("{at}.sx"));
                        acc.num(o.sz, num(&op["out"]["sz"]), || format!("{at}.sz"));
                    } else {
                        acc.num(sea_elevation(&s, x, z), num(&op["e"]), || format!("{at}.e"));
                    }
                }
                o => panic!("op {o}"),
            }
        }
    }
    assert!(ex.report() & acc.report());
}

fn load_mo(mo: &mut ShipMotion, b: &Value) {
    mo.heave = num(&b["heave"]);
    mo.pitch = num(&b["pitch"]);
    mo.roll = num(&b["roll"]);
    mo.v_heave = num(&b["vHeave"]);
    mo.v_pitch = num(&b["vPitch"]);
    mo.v_roll = num(&b["vRoll"]);
    mo.heel = num(&b["heel"]);
    mo.trim = num(&b["trim"]);
    mo.t = num(&b["t"]);
    mo.ph = f64s(&b["ph"]);
}
fn cmp_mo(acc: &mut Acc, mo: &ShipMotion, w: &Value, at: &str) {
    for (k, g) in [
        ("heave", mo.heave),
        ("pitch", mo.pitch),
        ("roll", mo.roll),
        ("vHeave", mo.v_heave),
        ("vPitch", mo.v_pitch),
        ("vRoll", mo.v_roll),
        ("heel", mo.heel),
        ("trim", mo.trim),
        ("t", mo.t),
    ] {
        acc.num(g, num(&w[k]), || format!("{at}.{k}"));
    }
    let ph = f64s(&w["ph"]);
    acc.eq(mo.ph.len(), ph.len(), || format!("{at}.ph.len"));
    for (j, (g, w)) in mo.ph.iter().zip(&ph).enumerate() {
        acc.num(*g, *w, || format!("{at}.ph{j}"));
    }
}

#[test]
fn ship_motion_one_step() {
    let g = golden();
    let mut acc = Acc::new("ship motion: one step from each recorded state (Tol::DEFAULT)", Tol::DEFAULT);
    let mut ex = Acc::new("ship motion: setSea's draws (EXACT)", Tol::EXACT);
    let mut steps = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("ship-")) {
        let name = c["name"].as_str().unwrap();
        let inp = &c["input"];
        let p = ship_params(inp["type"].as_str().unwrap()).unwrap();
        let mut sea = sea_of(&inp["sea"]);
        let seed = if inp["seed"].is_null() { 1.0 } else { num(&inp["seed"]) };
        let mut mo = ShipMotion::new(p, &sea, seed);
        for (j, (g, w)) in mo.ph.iter().zip(f64s(&inp["ph0"])).enumerate() {
            ex.num(*g, w, || format!("{name}.ph0[{j}]"));
        }
        for (i, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{i}");
            load_mo(&mut mo, &s["before"]);
            match s["op"].as_str().unwrap() {
                "setSea" => {
                    // the generator's cursor: the JS's draws so far (one per component at creation; the earlier
                    // setSea calls of this script)
                    sea = sea_of(&s["sea"]);
                    mo.set_sea(&sea);
                    let w = f64s(&s["after"]["ph"]);
                    for (j, (g, w)) in mo.ph.iter().zip(&w).enumerate() {
                        ex.num(*g, *w, || format!("{at}.ph{j}"));
                    }
                }
                "step" => {
                    let a = f64s(&s["args"]);
                    for (j, ph) in f64s(&s["seaPh"]).iter().enumerate() {
                        sea.all[j].ph = *ph;
                    }
                    let (u, yaw, yr) = (
                        a.get(1).copied().unwrap_or(0.0),
                        a.get(2).copied().unwrap_or(0.0),
                        a.get(3).copied().unwrap_or(0.0),
                    );
                    let at_pos = if a.len() >= 6 { Some((a[4], a[5])) } else { None };
                    mo.step(&sea, a[0], u, yaw, yr, at_pos);
                    cmp_mo(&mut acc, &mo, &s["after"], &at);
                    steps += 1;
                }
                o => panic!("op {o}"),
            }
        }
    }
    println!("ship motion: {steps} steps");
    assert!(ex.report() & acc.report());
}

#[test]
fn ship_point() {
    let g = golden();
    let mut acc = Acc::new("shipPointY / shipPointVY (Tol::DEFAULT)", Tol::DEFAULT);
    for (i, r) in g.case("point")["output"]["rows"].as_array().unwrap().iter().enumerate() {
        let y = f64s(&r["y"]);
        let v = f64s(&r["vy"]);
        acc.num(ship_point_y(y[0], y[1], y[2], y[3], y[4], y[5], y[6]), num(&r["Y"]), || format!("Y{i}"));
        acc.num(ship_point_vy(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7]), num(&r["VY"]), || format!("VY{i}"));
    }
    assert!(acc.report());
}

fn cmp_weather(acc: &mut Acc, w: &SeaWeather, d: &Value, at: &str) {
    for (k, g) in [
        ("base", w.base),
        ("cur", w.cur),
        ("target", w.target),
        ("dir0", w.dir0),
        ("dir", w.dir),
        ("dirTarget", w.dir_target),
        ("t", w.t),
        ("nextT", w.next_t),
        ("lastShown", w.last_shown),
    ] {
        acc.num(g, num(&d[k]), || format!("{at}.{k}"));
    }
    acc.eq(w.drift, d["drift"].as_bool().unwrap(), || format!("{at}.drift"));
}

#[test]
fn weather_scripts() {
    let g = golden();
    let mut acc = Acc::new("seaweather: the whole state after every operation (EXACT)", Tol::EXACT);
    let mut msgs = 0;
    for c in g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("weather-")) {
        let name = c["name"].as_str().unwrap();
        let a = f64s(&c["input"]["args"]);
        let mut w = SeaWeather::new(
            a.first().copied().unwrap_or(4.0),
            a.get(1).copied().unwrap_or(0.0),
            a.get(2).copied().unwrap_or(7.0),
        );
        for (i, op) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{i}");
            match op["op"].as_str().unwrap() {
                "create" => {}
                "set" => {
                    let d = if op["drift"].is_null() { None } else { op["drift"].as_bool() };
                    w.set(num(&op["ss"]), d);
                }
                "step" => {
                    let out = w.step(num(&op["dt"]));
                    let o = &op["out"];
                    acc.eq(out.is_some(), !o.is_null(), || format!("{at}.out?"));
                    if let (Some(out), false) = (&out, o.is_null()) {
                        acc.num(out.ss, num(&o["ss"]), || format!("{at}.out.ss"));
                        acc.num(out.dir, num(&o["dir"]), || format!("{at}.out.dir"));
                        acc.eq(out.msg.clone(), o["msg"].as_str().map(String::from), || format!("{at}.out.msg"));
                        msgs += out.msg.is_some() as usize;
                    }
                }
                o => panic!("op {o}"),
            }
            cmp_weather(&mut acc, &w, &op["state"], &at);
        }
    }
    println!("weather: {msgs} feed messages");
    assert!(acc.report());
}

#[test]
fn visibility() {
    let g = golden();
    let mut acc = Acc::new("underwaterVisibility (EXACT)", Tol::EXACT);
    let dec = |v: &Value| -> Option<f64> {
        match v.as_str() {
            Some("undef") => None,
            Some("nan") => Some(f64::NAN),
            Some("inf") => Some(f64::INFINITY),
            Some("-inf") => Some(f64::NEG_INFINITY),
            Some(s) => panic!("{s}"),
            None => Some(num(v)),
        }
    };
    for (i, r) in g.case("visibility")["output"]["rows"].as_array().unwrap().iter().enumerate() {
        let o = underwater_visibility(dec(&r["s"]), dec(&r["d"]));
        acc.num(o.near, num(&r["out"]["near"]), || format!("{i}.near"));
        acc.num(o.far, num(&r["out"]["far"]), || format!("{i}.far"));
        acc.num(o.body_range, num(&r["out"]["bodyRange"]), || format!("{i}.bodyRange"));
    }
    assert!(acc.report());
}

#[test]
fn sea_uniforms() {
    let g = golden();
    let mut acc = Acc::new("updateSeaUniforms (Tol::DEFAULT)", Tol::DEFAULT);
    let init = g.case("uniforms-initial");
    let u0 = SeaUniforms::default();
    for (k, v) in [
        ("uSeaP", u0.sea_p.to_vec()),
        ("uSeaD", u0.sea_d.to_vec()),
        ("uSeaK", u0.sea_k.to_vec()),
        ("uUWCol", u0.uw_col.to_vec()),
    ] {
        for (j, (g, w)) in v.iter().zip(f64s(&init["output"][k])).enumerate() {
            acc.num(*g, w, || format!("initial.{k}[{j}]"));
        }
    }
    acc.eq((SEA_N, SEA_NV, SEA_SHIPS), (14, 8, 6), || "SEA_N / NV / SHIPS".into());
    for c in
        g.cases().filter(|c| c["name"].as_str().unwrap().starts_with("uniforms-") && c["name"] != "uniforms-initial")
    {
        let name = c["name"].as_str().unwrap();
        let mut u = SeaUniforms::default();
        for (f, s) in c["steps"].as_array().unwrap().iter().enumerate() {
            let at = format!("{name}#{f}");
            let sea = sea_of(&s["sea"]);
            let units: Vec<SurfShip> = s["units"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| SurfShip {
                    x: num(&v["p"]["x"]),
                    y: num(&v["p"]["y"]),
                    z: num(&v["p"]["z"]),
                    yaw: num(&v["yaw"]),
                    dims: if v["dims"].is_null() { None } else { Some((num(&v["dims"]["L"]), num(&v["dims"]["W"]))) },
                    gone: v["gone"].as_bool().unwrap(),
                    sinking: if v["sinking"].is_null() { None } else { Some(num(&v["sinking"])) },
                    sky: v["sky"].as_bool().unwrap(),
                    waterline: if v["waterline"].is_null() {
                        None
                    } else {
                        Some((num(&v["waterline"]["hl"]), num(&v["waterline"]["hw"])))
                    },
                    speed: if v["speed"].is_null() { None } else { Some(num(&v["speed"])) },
                })
                .collect();
            update_sea_uniforms(&mut u, &sea, &units, (num(&s["cam"]["x"]), num(&s["cam"]["z"])));
            let o = &s["out"];
            let flat = |v: &Value| -> Vec<f64> { v.as_array().unwrap().iter().flat_map(f64s).collect() };
            let pairs: [(&str, Vec<f64>, Vec<f64>); 5] = [
                ("uWave", u.wave.iter().flatten().copied().collect(), flat(&o["uWave"])),
                ("uSeaP", u.sea_p.to_vec(), f64s(&o["uSeaP"])),
                ("uSeaD", u.sea_d.to_vec(), f64s(&o["uSeaD"])),
                ("uShipP", u.ship_p.iter().flatten().copied().collect(), flat(&o["uShipP"])),
                ("uShipD", u.ship_d.iter().flatten().copied().collect(), flat(&o["uShipD"])),
            ];
            for (k, got, want) in pairs {
                acc.eq(got.len(), want.len(), || format!("{at}.{k}.len"));
                for (j, (g, w)) in got.iter().zip(&want).enumerate() {
                    acc.num(*g, *w, || format!("{at}.{k}[{j}]"));
                }
            }
        }
    }
    assert!(acc.report());
}
