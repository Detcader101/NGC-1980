//! buildHueyClassic and buildHueyMesh (game/js/hueymodel.js) against tools/golden/models/hueymodel.mjs.

mod common;

use common::{Count, GeoTally, TexMap, check_geometry_full, check_material, same_patch};
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::Model;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::hueyhifi::HueyLook;
use ngc_models_air::hueymodel::{HueyMesh, build_huey_classic, build_huey_mesh};
use std::collections::HashMap;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/hueymodel.json"))
}

const CREW: [&str; 3] = ["pilot", "gunnerBody", "crewChiefBody"];

#[derive(Default)]
struct Pairing {
    mat: HashMap<u64, String>,
    key: HashMap<String, u64>,
}

impl Pairing {
    fn pair(&mut self, label: &str, js: u64, rs: &str) {
        let a = self.mat.entry(js).or_insert_with(|| rs.to_string()).clone();
        let b = *self.key.entry(rs.to_string()).or_insert(js);
        assert!(a == rs && b == js, "{label}: material JS #{js} paired with {rs}, but earlier with {a} / #{b}");
    }
}

fn js_mats(v: &Value) -> Vec<u64> {
    match v {
        Value::Array(a) => a.iter().map(|x| x.as_u64().unwrap()).collect(),
        x => vec![x.as_u64().unwrap()],
    }
}

fn check_objects(
    label: &str,
    md: &mut Model,
    want: &[Value],
    full: bool,
    pairing: &mut Pairing,
    c: &mut Count,
) -> Vec<ObjId> {
    let root = md.root;
    md.graph.update_matrix_world(root, true);
    let objs = md.graph.subtree(root);
    assert_eq!(objs.len(), want.len(), "{label}: object count");
    let index: HashMap<ObjId, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let ob = &md.graph[o];
        let name = w["name"].as_str().unwrap();
        let l = format!("{label}#{i} {name}");
        assert_eq!(ob.name, name, "{l}: name");
        assert_eq!(ob.visible, w["visible"].as_bool().unwrap(), "{l}: visible");
        for (k, (x, y)) in ob.matrix_world.to_array().iter().zip(f64s(&w["m"])).enumerate() {
            c.num(&format!("{l}.matrixWorld[{k}]"), *x, y, Tol::DEFAULT);
        }
        let is_mesh = md.scene.meshes.contains_key(&o);
        let crew = CREW.contains(&name);
        if full {
            let ty = w["type"].as_str().unwrap();
            if crew {
                assert!(ty == "Mesh" && !is_mesh, "{l}: crew place");
            } else {
                assert_eq!(if is_mesh { "Mesh" } else { "Group" }, ty, "{l}: type");
            }
            assert_eq!(ob.parent().map_or(-1, |p| index[&p] as i64), w["parent"].as_i64().unwrap(), "{l}: parent");
            if is_mesh {
                assert_eq!(md.scene.meshes[&o].render_order, w["renderOrder"].as_f64().unwrap(), "{l}: renderOrder");
            }
        }
        if is_mesh && !crew {
            let jm = js_mats(&w["mat"]);
            let rm: Vec<String> = md.mesh_materials(o).into_iter().map(str::to_string).collect();
            assert_eq!(jm.len(), rm.len(), "{l}: material count");
            for (a, b) in jm.iter().zip(&rm) {
                pairing.pair(&l, *a, b);
            }
        }
    }
    objs
}

fn look(v: &Value) -> HueyLook {
    let f = |k: &str| v.get(k).and_then(|x| x.as_f64());
    let b = |k: &str| v.get(k).and_then(|x| x.as_bool()).unwrap_or(false);
    HueyLook {
        nr: f("nr").unwrap_or(0.0),
        tx: f("tx").unwrap_or(0.0),
        ty: f("ty").unwrap_or(0.0),
        coll: f("coll").unwrap_or(0.0),
        cone: f("cone"),
        rotor_hp: f("rotorHp"),
        tail_lost: b("tailLost"),
        ped: f("ped").unwrap_or(0.0),
        cargo_door: f("cargoDoor"),
        aim: v.get("aim").map(|a| Vector3::from_array(&f64s(a), 0)),
        firing: b("firing"),
        rockets: f("rockets"),
        light: b("light"),
        run: b("run"),
        n1: f("n1").unwrap_or(0.0),
    }
}

#[test]
fn huey_classic_against_the_js() {
    let g = golden();
    let b = &g.case("build")["output"];
    let mut h = build_huey_classic();
    let mut pairing = Pairing::default();
    let mut c = Count::default();
    let objs_w = b["objects"].as_array().unwrap();
    let objs = check_objects("build", &mut h.model, objs_w, true, &mut pairing, &mut c);
    let mut t = GeoTally::default();
    let geos_w = b["geometries"].as_array().unwrap();
    for (i, (o, w)) in objs.iter().zip(objs_w).enumerate() {
        let Some(part) = h.model.scene.meshes.get(o) else { continue };
        let gi = w["geo"].as_u64().unwrap() as usize;
        check_geometry_full(&format!("#{i} {}", w["name"].as_str().unwrap()), &part.geometry, &geos_w[gi], &mut t);
    }
    println!("classic build: {} objects; matrices {}", objs_w.len(), c.share());
    println!("{}", t.summary("classic geometry"));
    // handles
    let hw = &b["handles"];
    let n = |o: ObjId| h.model.graph[o].name.clone();
    let p = &h.parts;
    for (got, key) in [
        (p.mast, "mast"),
        (p.spin, "spin"),
        (p.teeter, "teeter"),
        (p.stab, "stab"),
        (p.disc, "disc"),
        (p.swash, "swash"),
        (p.tail_rotor, "tailRotor"),
        (p.elevator, "elevator"),
        (p.gun, "gun"),
        (p.gunner, "gunner"),
        (p.beam, "beam"),
    ] {
        assert_eq!(n(got), hw[key].as_str().unwrap(), "handle {key}");
    }
    // animation
    let mut k = 0;
    let mut mc = Count::default();
    while let Some(case) = g.cases().find(|x| x["name"] == format!("anim-{k}")) {
        let inp = &case["input"];
        h.animate(
            &look(&inp["S"]),
            inp["dt"].as_f64().unwrap(),
            inp["time"].as_f64().unwrap(),
            inp["inside"].as_bool().unwrap(),
        );
        let out = &case["output"];
        check_objects(
            &format!("anim-{k}"),
            &mut h.model,
            out["objects"].as_array().unwrap(),
            false,
            &mut pairing,
            &mut c,
        );
        for (ji, key) in pairing.mat.clone() {
            let w = &out["materials"][ji as usize];
            let m = h.model.material(&key).unwrap();
            for (j, (x, y)) in [m.color.r, m.color.g, m.color.b].iter().zip(f64s(&w["color"])).enumerate() {
                mc.num(&format!("anim-{k} {key}.color[{j}]"), *x, y, Tol::DEFAULT);
            }
            mc.num(&format!("anim-{k} {key}.opacity"), m.opacity, w["opacity"].as_f64().unwrap(), Tol::DEFAULT);
        }
        k += 1;
    }
    assert!(k >= 6);
    // materials (after the animation: the beacon / nav materials have been drawn with)
    let mats_w = g.case("materials")["output"]["materials"].as_array().unwrap();
    let mut tex = TexMap::default();
    let mut matc = Count::default();
    for (ji, key) in &pairing.mat {
        matc.add(check_material(
            &format!("{key} (JS #{ji})"),
            h.model.material(key).unwrap(),
            &mats_w[*ji as usize],
            &mut tex,
            &same_patch,
        ));
    }
    assert_eq!(pairing.mat.len() + 1, mats_w.len(), "every JS material but the crew's");
    println!(
        "classic: {k} animation states, objects {}; materials {}; dynamic values {}",
        c.share(),
        matc.share(),
        mc.share()
    );
}

#[test]
fn huey_mesh_choice() {
    let c = &golden().case("choice")["output"];
    assert_eq!(c["default"].as_str().unwrap(), "hifi");
    assert_eq!(c["classic"].as_str().unwrap(), "classic");
    assert!(matches!(build_huey_mesh(false), HueyMesh::HiFi(_)));
    let mut m = build_huey_mesh(true);
    assert!(matches!(m, HueyMesh::Classic(_)));
    m.animate(&HueyLook { nr: 1.0, ..HueyLook::default() }, 0.016, 0.1, false);
    assert!(m.model().graph.len() > 100);
}
