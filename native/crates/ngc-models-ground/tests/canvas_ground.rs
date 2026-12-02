//! The ground vehicles' canvas drawings against the JS's recording canvas (tools/golden/models/canvas-ground-*.mjs):
//! every call, in order, with its arguments (numbers at Tol::DEFAULT, strings exactly). Math.random is the exporter's
//! mulberry32, taken from where it stood as each canvas was made.

use ngc_canvas::{Ctx2d, Measure, Tape, stub_measure};
use ngc_core::rng::Mulberry32;
use ngc_golden::{Acc, Golden, Tol, Value};
use ngc_models_ground::canvas::{self, Draw};
use ngc_models_ground::modelkit::{CanvasTex, STENCIL_FONT};
use std::sync::Arc;

/// A model's drawing by name, with the dice it draws.
type DrawFn<'a> = dyn FnMut(&str, &mut dyn FnMut() -> f64) -> Option<Tape> + 'a;

fn stub() -> Measure {
    Arc::new(stub_measure)
}

/// Mulberry32(seed) advanced `skip` numbers, counting what is drawn after.
struct Dice {
    g: Mulberry32,
    used: usize,
}
impl Dice {
    fn at(seed: u32, skip: u64) -> Dice {
        let mut g = Mulberry32::new(seed);
        for _ in 0..skip {
            g.next_f64();
        }
        Dice { g, used: 0 }
    }
    fn next(&mut self) -> f64 {
        self.used += 1;
        self.g.next_f64()
    }
}

/// The canvases of one model (`<model> canvases` and `<model> <name>`): names in creation order, sizes, each tape
/// drawn with the dice from where the JS's stood. Returns the calls compared.
fn check_model(g: &Golden, model: &str, names: Vec<String>, draw: &mut DrawFn, acc: &mut Acc) -> usize {
    let head = &g.case(&format!("{model} canvases"));
    let seed = head["input"]["seed"].as_u64().unwrap() as u32;
    let out = &head["output"];
    let keys: Vec<String> = out["keys"].as_array().unwrap().iter().map(|k| k.as_str().unwrap().to_string()).collect();
    assert_eq!(names, keys, "{model}: canvas names in creation order");
    let at: Vec<u64> = out["randomAt"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
    let mut calls = 0;
    for (i, k) in keys.iter().enumerate() {
        let want = &g.case(&format!("{model} {k}"))["output"];
        let mut d = Dice::at(seed, at[i]);
        let got = draw(k, &mut || d.next()).unwrap_or_else(|| panic!("{model} {k}: no drawing"));
        acc.json(&got.to_json(), want, &format!("{model} {k}"));
        calls += want["ops"].as_array().map_or(0, Vec::len);
    }
    assert!(draw("nothing", &mut || 0.5).is_none(), "{model}: an unknown name");
    println!("{model}: {} canvases, {calls} calls", keys.len());
    calls
}

fn s(v: &Value) -> String {
    v.as_str().unwrap().to_string()
}

#[test]
fn modelkit_drawings_against_the_js() {
    let g = Golden::load("models/canvas-ground-modelkit.json");
    let mut acc = Acc::new("modelkit drawings", Tol::DEFAULT);
    let mut calls = 0;
    for c in g.cases() {
        let (inp, out) = (&c["input"], &c["output"]);
        let a = inp["args"].as_array().unwrap();
        let t = match inp["fn"].as_str().unwrap() {
            "star" => CanvasTex {
                key: String::new(),
                width: 256,
                height: 256,
                recipe: String::new(),
                draw: Draw::Star { ring: a[0].as_bool().unwrap() },
            },
            "stencil" => CanvasTex {
                key: String::new(),
                width: a.get(1).map_or(512, |v| v.as_u64().unwrap() as u32),
                height: a.get(2).map_or(96, |v| v.as_u64().unwrap() as u32),
                recipe: String::new(),
                draw: Draw::Stencil {
                    text: s(&a[0]),
                    color: a.get(3).map_or("#e2dfcf".into(), s),
                    font: a.get(4).map_or(STENCIL_FONT.into(), s),
                },
            },
            f => panic!("{f}"),
        };
        let mut d = Dice::at(inp["seed"].as_u64().unwrap() as u32, 0);
        let mut x = Ctx2d::with_measure(t.width, t.height, stub());
        canvas::draw_tex(&mut x, &t, &mut || d.next());
        // the drawing's dice, then 8 more: the CanvasTexture's and its Source's uuids (THREE.MathUtils.generateUUID)
        assert_eq!(d.used as u64 + 8, out["calls"].as_u64().unwrap(), "{}: Math.random calls", c["name"]);
        acc.json(&x.into_tape().to_json(), &out["tape"], c["name"].as_str().unwrap());
        calls += out["tape"]["ops"].as_array().unwrap().len();
    }
    println!("modelkit: {calls} calls");
    assert!(acc.report());
}

#[test]
fn m151_and_m35_decals_against_the_js() {
    use ngc_models_ground::{m35model::build_m35_mesh, m151model::build_m151_mesh};
    let st = stub();
    let mut acc = Acc::new("M151 / M35 decals", Tol::DEFAULT);
    let a = build_m151_mesh(|_| {});
    let g = Golden::load("models/canvas-ground-m151.json");
    check_model(&g, "m151", a.canvas_names(), &mut |n, r| a.draw_canvas_with(n, &st, r), &mut acc);
    let b = build_m35_mesh(|_| {});
    let g = Golden::load("models/canvas-ground-m35.json");
    check_model(&g, "m35", b.canvas_names(), &mut |n, r| b.draw_canvas_with(n, &st, r), &mut acc);
    assert!(a.draw_canvas("starfalse", &st).is_some());
    assert!(acc.report());
}

fn look_of(v: &Value) -> ngc_models_ground::modelkit::Look {
    let f = |k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let b = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    ngc_models_ground::modelkit::Look {
        steer: f("steer"),
        throttle: f("throttle"),
        brake: f("brake"),
        clutch: f("clutch"),
        handbrake: f("handbrake"),
        gear: f("gear") as i32,
        range: v["range"].as_str().unwrap().chars().next().unwrap(),
        fwd: b("fwd"),
        horn: b("horn"),
        kmh: f("kmh"),
        odo: f("odo"),
        fuel: f("fuel"),
        temp: f("temp"),
        oil: f("oil"),
        rpm: f("rpm"),
        air: f("air"),
        battery: f("battery"),
        running: b("running"),
        generator: b("gen"),
        lights: b("lights"),
        starter: b("starter"),
        ignition: b("ignition"),
        fire: v["dmg"].get("fire").and_then(Value::as_f64).unwrap_or(0.0),
        ..Default::default()
    }
}

#[test]
fn panels_and_glow_against_the_js() {
    use ngc_geo::Model;
    use ngc_models_ground::{cabin::Cabin, interior::build_interior, m35model, m151model};
    let st = stub();
    let g = Golden::load("models/canvas-ground-interior.json");
    let mut acc = Acc::new("instrument panels", Tol::DEFAULT);
    let (mut calls, mut redraws) = (0, 0);
    for ty in ["m151", "m35", "landrover", "hilux", "beetle", "lada"] {
        let spec = ngc_ground::wheeled::spec::by_id(ty);
        let (mut md, screen) = match ty {
            "m151" => {
                let a = m151model::build_m151_mesh(|_| {});
                (a.model, Some(a.screen))
            }
            "m35" => {
                let a = m35model::build_m35_mesh(|_| {});
                (a.model, Some(a.screen))
            }
            _ => (Model::new(), None),
        };
        let mut int = build_interior(&spec, &mut md);
        let model = format!("interior {ty}");
        let key = format!("interior.{ty}");
        let head = &g.case(&format!("{model} canvases"));
        let seed = head["input"]["seed"].as_u64().unwrap() as u32;
        let at: Vec<u64> = head["output"]["randomAt"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap()).collect();
        assert_eq!(head["output"]["keys"][0], key.as_str());
        assert_eq!(int.canvas_names(), vec![key.clone()]);
        // the background (made second, drawn at once with the wear)
        let mut d = Dice::at(seed, at[1]);
        let bg = Arc::new(int.draw_background(&st, &mut || d.next()));
        acc.json(&bg.to_json(), &g.case(&format!("{model} {key}.bg"))["output"], &format!("{model} bg"));
        // the panel as the build leaves it, and through draw_canvas_with
        let want = &g.case(&format!("{model} {key}"))["output"];
        acc.json(&int.draw_panel(&st, &bg, &int.panel_look).to_json(), want, &format!("{model} first"));
        let mut d = Dice::at(seed, at[1]);
        acc.json(
            &int.draw_canvas_with(&key, &st, &mut || d.next()).unwrap().to_json(),
            want,
            &format!("{model} canvas"),
        );
        calls += want["ops"].as_array().unwrap().len();
        if ty == "m151" {
            let mut cab = Cabin::new(ty, true);
            cab.attach(&mut md, Some(&int), screen, &spec);
            let gl = &g.case("cabin canvases");
            assert_eq!(gl["output"]["keys"][0], "cabin.glow");
            assert_eq!(cab.canvas_names(), vec!["cabin.glow".to_string()]);
            acc.json(
                &cab.draw_canvas("cabin.glow", &st).unwrap().to_json(),
                &g.case("cabin cabin.glow")["output"],
                "glow",
            );
        }
        // the script
        let sc = &g.case(&format!("{model} steps"));
        let looks = sc["input"]["looks"].as_array().unwrap();
        for (k, (s, out)) in
            sc["input"]["steps"].as_array().unwrap().iter().zip(sc["output"]["steps"].as_array().unwrap()).enumerate()
        {
            let base = serde_json_base(&looks[s[0].as_u64().unwrap() as usize]);
            let redrawn = int.update_live(&mut md, &look_of(&base), s[1].as_f64().unwrap(), s[2].as_bool().unwrap());
            assert_eq!(redrawn, out["redrawn"].as_bool().unwrap(), "{model} step {k}: redrawn");
            if redrawn {
                redraws += 1;
                // the state the last drawing left: only what every drawing sets before it uses it (none touches the
                // drawImage of the background: no alpha, no compositing, no transform)
                for k in out["leak"].as_object().unwrap().keys() {
                    assert!(
                        ["fillStyle", "strokeStyle", "lineWidth", "font", "textAlign", "textBaseline"]
                            .contains(&k.as_str()),
                        "{model} step {k}: leaked state"
                    );
                }
                let tape = int.draw_panel(&st, &bg, &int.panel_look);
                let got = tape.to_json();
                acc.json(&got["ops"], &out["ops"], &format!("{model} step {k}"));
                calls += tape.ops.len();
            }
        }
    }
    println!("panels: {calls} calls, {redraws} redraws");
    assert!(acc.report());
}

/// A script look with the base controls the exporter merges in (`{ ...base, ...LOOKS[i] }`).
fn serde_json_base(l: &Value) -> Value {
    let mut v = ngc_golden::Value::Object(Default::default());
    for (k, d) in [("range", Value::from("H")), ("dmg", Value::Null)] {
        v[k] = d;
    }
    for (k, x) in l.as_object().unwrap() {
        v[k.as_str()] = x.clone();
    }
    v
}

#[test]
fn armour_and_cars_markings_against_the_js() {
    use ngc_models_ground::{civmodel::build_civ_mesh, m113model::build_m113_mesh, tankmodel::build_m60a3_mesh};
    let st = stub();
    let mut acc = Acc::new("armour and car markings", Tol::DEFAULT);
    let g = Golden::load("models/canvas-ground-tankmodel.json");
    let t = build_m60a3_mesh(3.7, 1.0);
    check_model(&g, "m60a3", t.canvas_names(), &mut |n, r| t.draw_canvas_with(n, &st, r), &mut acc);
    let g = Golden::load("models/canvas-ground-m113model.json");
    let a = build_m113_mesh(8.3, 1.0, false, ("2-41IN", "C-12"));
    check_model(&g, "m113a2", a.canvas_names(), &mut |n, r| a.draw_canvas_with(n, &st, r), &mut acc);
    let a = build_m113_mesh(4.1, 0.8, true, ("5-52ADA", "A-23"));
    check_model(&g, "m741a1", a.canvas_names(), &mut |n, r| a.draw_canvas_with(n, &st, r), &mut acc);
    let g = Golden::load("models/canvas-ground-civmodel.json");
    for id in ["landrover", "hilux", "beetle", "lada"] {
        let c = build_civ_mesh(&ngc_ground::wheeled::spec::by_id(id), 0.0, true);
        check_model(&g, id, c.canvas_names(), &mut |n, r| c.draw_canvas_with(n, &st, r), &mut acc);
    }
    assert!(acc.report());
}

/// A model's canvases exported by count (`#0`, `#1`... in creation order): the port's names paired by position.
fn check_positional(
    g: &Golden,
    model: &str,
    names: &[String],
    draw: &dyn Fn(&str) -> Option<Tape>,
    acc: &mut Acc,
) -> usize {
    let head = &g.case(&format!("{model} canvases"))["output"];
    let keys = head["keys"].as_array().unwrap();
    assert_eq!(names.len(), keys.len(), "{model}: canvases made");
    let mut calls = 0;
    for (i, (n, k)) in names.iter().zip(keys).enumerate() {
        let want = &g.case(&format!("{model} {}", k.as_str().unwrap()))["output"];
        let got = draw(n).unwrap_or_else(|| panic!("{model} {n}: no drawing"));
        assert_eq!(
            [got.width as u64, got.height as u64],
            [head["sizes"][i][0].as_u64().unwrap(), head["sizes"][i][1].as_u64().unwrap()]
        );
        acc.json(&got.to_json(), want, &format!("{model} {n}"));
        calls += want["ops"].as_array().unwrap().len();
    }
    assert!(draw("nothing").is_none());
    println!("{model}: {} canvases, {calls} calls as built", names.len());
    calls
}

/// A script step's redraws against the port's: the same canvases (by position), each drawn now like the JS's added
/// calls, inheriting only state every drawing sets before use.
fn check_redraws(
    model: &str,
    k: usize,
    names: &[String],
    got: &[String],
    want: &Value,
    draw: &dyn Fn(&str) -> Option<Tape>,
    acc: &mut Acc,
) -> usize {
    let r = want["redrawn"].as_array().unwrap();
    let wn: Vec<String> = r.iter().map(|x| names[x["i"].as_u64().unwrap() as usize].clone()).collect();
    let mut gs = got.to_vec();
    gs.sort();
    gs.dedup();
    let mut ws = wn.clone();
    ws.sort();
    assert_eq!(gs, ws, "{model} step {k}: the canvases redrawn");
    let mut calls = 0;
    for (x, n) in r.iter().zip(&wn) {
        for key in x["leak"].as_object().unwrap().keys() {
            assert!(
                ["fillStyle", "strokeStyle", "lineWidth", "font", "textAlign", "textBaseline"].contains(&key.as_str()),
                "{model} step {k}: leaked {key}"
            );
        }
        let t = draw(n).unwrap();
        acc.json(&t.to_json()["ops"], &x["ops"], &format!("{model} step {k} {n}"));
        calls += t.ops.len();
    }
    calls
}

#[test]
fn armour_interiors_against_the_js() {
    use ngc_models_ground::tankinterior::{M113InteriorIn, TankInteriorIn, build_m113_interior, build_tank_interior};
    let st = stub();
    let g = Golden::load("models/canvas-ground-tankinterior.json");
    let mut acc = Acc::new("armour interiors", Tol::DEFAULT);
    let f = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let b = |v: &Value, k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
    // ---- the M60A3
    let mut i = build_tank_interior();
    let names = i.canvas_names();
    let mut calls = check_positional(&g, "m60 interior", &names, &|n| i.draw_canvas(n, &st), &mut acc);
    let sc = &g.case("m60 interior steps");
    for (k, (s, want)) in
        sc["input"]["steps"].as_array().unwrap().iter().zip(sc["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let gu = i.gunner;
        i.model.graph[gu].visible = !b(s, "gunnerHidden");
        let sel = match s["gun"].get("round").and_then(Value::as_str).unwrap_or(s["next"].as_str().unwrap()) {
            "M735" => "M735",
            "M456" => "M456",
            "M393" => "M393",
            _ => "",
        };
        let inp = TankInteriorIn {
            steer: 0.1,
            throttle: 0.2,
            range: 'H',
            ready: s["gun"]["state"] == "ready",
            oil_p: f(s, "oilP"),
            master: b(s, "master"),
            generator: b(s, "gen"),
            temp: f(s, "temp"),
            fwd: f(s, "fwd"),
            w: f(s, "w"),
            running: b(s, "running"),
            fuel: f(s, "fuel"),
            fuel_l: 1457.0,
            volts: f(s, "volts"),
            laser_range: s["laser"].get("range").and_then(Value::as_f64),
            battlesight: b(&s["fc"], "battlesight"),
            sel,
            solved: b(&s["fc"], "solved"),
            laser_ready: b(&s["laser"], "ready"),
            stab: b(s, "stab"),
            hyd_p: f(s, "hydP"),
            tts_cool: f(s, "ttsCool"),
            ..Default::default()
        };
        let got = i.update(&inp, s.get("dt").and_then(Value::as_f64).unwrap_or(0.05));
        calls += check_redraws("m60 interior", k, &names, &got, want, &|n| i.draw_canvas(n, &st), &mut acc);
    }
    // ---- the M113A2
    let mut i = build_m113_interior();
    let names = i.canvas_names();
    calls += check_positional(&g, "m113 interior", &names, &|n| i.draw_canvas(n, &st), &mut acc);
    let sc = &g.case("m113 interior steps");
    for (k, (s, want)) in
        sc["input"]["steps"].as_array().unwrap().iter().zip(sc["output"]["steps"].as_array().unwrap()).enumerate()
    {
        let d = i.driver;
        i.model.graph[d].visible = !b(s, "driverHidden");
        let inp = M113InteriorIn {
            range: "1".into(),
            oil_p: 1.0,
            generator: true,
            fwd: f(s, "fwd"),
            w: f(s, "w"),
            running: b(s, "running"),
            temp: f(s, "temp"),
            fuel: f(s, "fuel"),
            fuel_l: 360.0,
            volts: f(s, "volts"),
            ..Default::default()
        };
        let got = i.update(&inp, s.get("dt").and_then(Value::as_f64).unwrap_or(0.05));
        calls += check_redraws("m113 interior", k, &names, &got, want, &|n| i.draw_canvas(n, &st), &mut acc);
    }
    println!("armour interiors: {calls} calls");
    assert!(acc.report());
}

#[test]
fn station_plates_against_the_js() {
    use ngc_models_ground::armorstations::{InteriorRef, build_stations};
    use ngc_models_ground::{m113model::build_m113_mesh, tankinterior::*, tankmodel::build_m60a3_mesh};
    let st = stub();
    let g = Golden::load("models/canvas-ground-armorstations.json");
    let mut acc = Acc::new("station plates", Tol::DEFAULT);
    let mut ext = build_m60a3_mesh(3.7, 1.0).model;
    let mut t = build_tank_interior();
    let s = build_stations(InteriorRef::M60(&mut t), &mut ext);
    check_positional(&g, "m60 stations", &s.canvas_names(), &|n| s.draw_canvas(n, &st), &mut acc);
    let mut ext = build_m113_mesh(8.3, 1.0, false, ("2-41IN", "C-12")).model;
    let mut mi = build_m113_interior();
    let s = build_stations(InteriorRef::M113(&mut mi), &mut ext);
    check_positional(&g, "m113 stations", &s.canvas_names(), &|n| s.draw_canvas(n, &st), &mut acc);
    assert!(acc.report());
}
