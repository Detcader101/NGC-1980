//! tankinterior.js against tools/golden/models/ground-tankinterior.mjs: the M60A3's three station roots and the M113A2's
//! interior with the ramp and cargo-hatch roots (tree, geometry, materials), then the update scripts.

mod common;

use common::{Count, Pairing, check_build_case, check_materials_case, check_state, totals};
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Golden, Value, f64s};
use ngc_models_ground::tankinterior::{
    M113_EYE_COMMANDER, M113_EYE_DRIVER, M113_EYE_TROOPS, M113InteriorIn, TankInteriorIn, build_m113_interior,
    build_tank_interior,
};

/// Run a check with `root` as the model's root (the stations are roots of their own in one graph).
fn as_root<T>(md: &mut Model, root: ObjId, f: impl FnOnce(&mut Model) -> T) -> T {
    let keep = md.root;
    md.root = root;
    let r = f(md);
    md.root = keep;
    r
}

fn build_roots(label: &str, md: &mut Model, b: &Value, roots: &[(&str, ObjId)]) -> Pairing {
    let mut pairing = Pairing::default();
    for (k, r) in roots {
        let (p, _) = as_root(md, *r, |md| check_build_case(&format!("{label} {k}"), md, &b[*k], &[]));
        for (js, rs) in p.mat {
            pairing.pair(label, js, &rs);
        }
        println!("{label} {k} totals: {}", as_root(md, *r, |md| totals(md, &[])));
    }
    pairing
}

fn check_roots(
    label: &str,
    md: &mut Model,
    out: &Value,
    roots: &[(&str, ObjId)],
    pairing: &mut Pairing,
    c: &mut Count,
) {
    for (k, r) in roots {
        let o = serde_like(out, k);
        as_root(md, *r, |md| check_state(&format!("{label} {k}"), md, &o, pairing, c));
    }
}

/// `{ objects: out[k], materials: out.materials }`
fn serde_like(out: &Value, k: &str) -> Value {
    let mut m = ngc_golden::Value::Object(Default::default());
    m["objects"] = out[k].clone();
    m["materials"] = out["materials"].clone();
    m
}

#[test]
fn tank_interiors_against_the_js() {
    let g = Golden::load("models/ground-tankinterior.json");
    // ---- the M60A3
    let mut i = build_tank_interior();
    let roots = [("group", i.model.root), ("gunner", i.gunner), ("commander", i.commander)];
    let mut pairing = build_roots("m60 interior", &mut i.model, &g.case("m60-build")["output"], &roots);
    let mut c = Count::default();
    for k in 0.. {
        let Some(case) = g.cases().find(|x| x["name"] == format!("m60-step-{k}")) else { break };
        let (v, inp) = (&case["input"]["V"], &case["input"]["IN"]);
        let f = |o: &Value, k: &str| o.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        let s = TankInteriorIn {
            steer: f(v, "steer"),
            throttle: f(v, "throttle"),
            brake: f(v, "brake"),
            range: v["range"].as_str().unwrap().chars().next().unwrap(),
            park: inp["park"].as_bool().unwrap(),
            trav: f(inp, "trav"),
            elev: f(inp, "elev"),
            recoil: f(v, "recoil"),
            ready: v["state"] == "ready",
            oil_p: f(v, "oilP"),
            master: v["master"].as_bool().unwrap(),
            generator: v["gen"].as_bool().unwrap(),
            temp: f(v, "temp"),
            fwd: f(v, "fwd"),
            ..Default::default()
        };
        i.update(&s, case["input"]["dt"].as_f64().unwrap());
        check_roots(&format!("m60 step-{k}"), &mut i.model, &case["output"], &roots, &mut pairing, &mut c);
    }
    println!("m60 interior script: {}", c.share());
    let canv: Vec<(String, u32, u32)> = i.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
    check_materials_case("m60 interior", &i.model, &pairing, &g.case("m60-materials")["output"], &canv);
    // ---- the M113A2
    let mut i = build_m113_interior();
    let b = &g.case("m113-build")["output"];
    assert_eq!(M113_EYE_DRIVER.to_vec(), f64s(&b["eyes"]["driver"]));
    assert_eq!(M113_EYE_TROOPS.to_vec(), f64s(&b["eyes"]["troops"]));
    assert_eq!(M113_EYE_COMMANDER.to_vec(), f64s(&b["eyes"]["commander"]));
    let roots = [("group", i.model.root), ("rampIn", i.ramp_in), ("cargoIn", i.cargo_in)];
    let mut pairing = build_roots("m113 interior", &mut i.model, b, &roots);
    let mut c = Count::default();
    for k in 0.. {
        let Some(case) = g.cases().find(|x| x["name"] == format!("m113-step-{k}")) else { break };
        let v = &case["input"]["V"];
        let f = |k: &str| v[k].as_f64().unwrap();
        let s = M113InteriorIn {
            steer: f("steer"),
            brake: f("brake"),
            throttle: f("throttle"),
            range: v["range"].as_str().unwrap().into(),
            pumps: v["pumps"].as_bool().unwrap(),
            oil_p: f("oilP"),
            generator: v["gen"].as_bool().unwrap(),
            fwd: f("fwd"),
            seats: f64s(&v["seats"]).iter().map(|&x| x != 0.0).collect(),
            ..Default::default()
        };
        i.update(&s, case["input"]["dt"].as_f64().unwrap());
        check_roots(&format!("m113 step-{k}"), &mut i.model, &case["output"], &roots, &mut pairing, &mut c);
    }
    println!("m113 interior script: {}", c.share());
    let canv: Vec<(String, u32, u32)> = i.canvases.iter().map(|t| (t.key.clone(), t.width, t.height)).collect();
    check_materials_case("m113 interior", &i.model, &pairing, &g.case("m113-materials")["output"], &canv);
}
