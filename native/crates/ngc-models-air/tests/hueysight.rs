//! hueysight.js (the XM60 reflex sight) against tools/golden/models/hueysight.mjs.

mod common;

use common::{Count, GeoTally, TexMap, check_geometry_full, check_material, same_patch};
use ngc_core::three::{Color, Euler, Matrix4, ObjId, Quaternion, Vector3};
use ngc_geo::primitives::box_geometry;
use ngc_geo::{Material, MaterialKind, Model};
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_air::hueysight::{HueySight, MIL, SIGHT_HARMONY, build_huey_sight, sight_line};
use std::collections::HashMap;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/hueysight.json"))
}

fn nums(c: &mut Count, l: &str, got: &[f64], want: &Value, tol: Tol) {
    let w = f64s(want);
    assert_eq!(got.len(), w.len(), "{l}: length");
    for (i, (x, y)) in got.iter().zip(&w).enumerate() {
        c.num(&format!("{l}[{i}]"), *x, *y, tol);
    }
}

/// The sight as the cockpit builds it: its Lambert factory (half emissive) and invisible hit boxes.
fn build() -> (Model, HueySight) {
    let mut md = Model::new();
    let root = md.root;
    let hit_m = md.add_material(Material {
        key: "hit".into(),
        kind: MaterialKind::Basic,
        visible: false,
        ..Material::default()
    });
    let mut mk = |md: &mut Model, c: u32| {
        let col = Color::from_hex(c as f64);
        md.add_material(Material {
            kind: MaterialKind::Lambert,
            color: col,
            emissive: col.multiply_scalar(0.5),
            ..Material::default()
        })
    };
    let mut hit = |md: &mut Model, _id: &'static str, b: [f64; 6], p: ObjId, _label: &'static str| {
        let o = md.add_mesh(p, "", box_geometry(b[0], b[1], b[2]), &hit_m);
        md.graph[o].position = Vector3::new(b[3], b[4], b[5]);
        o
    };
    let s = build_huey_sight(&mut md, root, Vector3::new(0.55, 0.16, -1.95), &mut mk, &mut hit, [0.55, 0.455, -2.28]);
    (md, s)
}

fn check_objects(
    l: &str,
    md: &mut Model,
    want: &[Value],
    full: bool,
    pair: &mut HashMap<u64, String>,
    c: &mut Count,
    t: &mut GeoTally,
) {
    let root = md.root;
    md.graph.update_matrix_world(root, true);
    let objs = md.graph.subtree(root);
    assert_eq!(objs.len(), want.len(), "{l}: objects");
    let index: HashMap<ObjId, usize> = objs.iter().enumerate().map(|(i, o)| (*o, i)).collect();
    for (i, (&o, w)) in objs.iter().zip(want).enumerate() {
        let ll = format!("{l}#{i}");
        assert_eq!(md.graph[o].name, w["name"].as_str().unwrap(), "{ll}: name");
        assert_eq!(md.graph[o].visible, w["visible"].as_bool().unwrap(), "{ll}: visible");
        nums(c, &format!("{ll}.matrixWorld"), &md.graph[o].matrix_world.to_array(), &w["m"], Tol::DEFAULT);
        let is_mesh = md.scene.meshes.contains_key(&o);
        if full {
            assert_eq!(if is_mesh { "Mesh" } else { "Group" }, w["type"].as_str().unwrap(), "{ll}: type");
            assert_eq!(
                md.graph[o].parent().map_or(-1, |p| index[&p] as i64),
                w["parent"].as_i64().unwrap(),
                "{ll}: parent"
            );
            if is_mesh {
                assert_eq!(md.scene.meshes[&o].render_order, w["renderOrder"].as_f64().unwrap(), "{ll}: renderOrder");
                check_geometry_full(&ll, &md.scene.meshes[&o].geometry, &w["geo"], t);
            }
        }
        if is_mesh {
            let key = md.scene.meshes[&o].material.clone();
            let a = pair.entry(w["mat"].as_u64().unwrap()).or_insert_with(|| key.clone()).clone();
            assert_eq!(a, key, "{ll}: material pairing");
        }
    }
}

fn uniforms(c: &mut Count, l: &str, s: &HueySight, w: &Value) {
    let u = &s.uniforms;
    nums(c, &format!("{l}.toLocal"), &u.to_local.to_array(), &w["toLocal"], Tol::DEFAULT);
    nums(c, &format!("{l}.bore"), &u.bore.to_array(), &w["bore"], Tol::DEFAULT);
    nums(c, &format!("{l}.right"), &u.right.to_array(), &w["right"], Tol::DEFAULT);
    nums(c, &format!("{l}.up"), &u.up.to_array(), &w["up"], Tol::DEFAULT);
    nums(
        c,
        &format!("{l}.lamp/glass"),
        &[u.lamp, u.glass],
        &Value::Array(vec![w["lamp"].clone(), w["glass"].clone()]),
        Tol::EXACT,
    );
    nums(c, &format!("{l}.color"), &[u.color.r, u.color.g, u.color.b], &w["color"], Tol::EXACT);
}

#[test]
fn huey_sight_against_the_js() {
    let g = golden();
    let mut c = Count::default();
    let sl = &g.case("sightLine");
    assert_eq!(MIL, sl["output"]["mil"].as_f64().unwrap());
    let h = &sl["output"]["harmony"];
    assert_eq!(
        [SIGHT_HARMONY.range, SIGHT_HARMONY.v, SIGHT_HARMONY.g],
        [h["range"].as_f64().unwrap(), h["v"].as_f64().unwrap(), h["g"].as_f64().unwrap()]
    );
    for (i, e) in sl["input"]["eyes"].as_array().unwrap().iter().enumerate() {
        let v = sight_line(Vector3::from_array(&f64s(e), 0), &SIGHT_HARMONY);
        nums(&mut c, &format!("sightLine{i}"), &v.to_array(), &sl["output"]["lines"][i], Tol::DEFAULT);
    }
    let (mut md, mut s) = build();
    let b = &g.case("build")["output"];
    let mut pair = HashMap::new();
    let mut t = GeoTally::default();
    check_objects("build", &mut md, b["objects"].as_array().unwrap(), true, &mut pair, &mut c, &mut t);
    uniforms(&mut c, "build", &s, &b["uniforms"]);
    let hw: Vec<(String, String)> = b["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| (h[0].as_str().unwrap().into(), h[1].as_str().unwrap().into()))
        .collect();
    let hr: Vec<(String, String)> = s.hits.iter().map(|(_, id, l)| (id.to_string(), l.to_string())).collect();
    assert_eq!(hr, hw, "hit boxes");
    println!("{}", t.summary("sight geometry"));
    let mut k = 0;
    while let Some(case) = g.cases().find(|x| x["name"] == format!("step-{k}")) {
        let inp = &case["input"];
        let out = &case["output"];
        match inp["op"].as_str().unwrap() {
            "update" => {
                let f = f64s(&inp["f"]);
                let q = Quaternion::from_euler(Euler::xyz(f[0], f[1], f[2]));
                s.update(
                    &mut md,
                    inp["dt"].as_f64().unwrap(),
                    &Matrix4::compose(Vector3::new(f[3], f[4], f[5]), q, Vector3::new(1.0, 1.0, 1.0)),
                );
            }
            "toggle" => assert_eq!(s.toggle(inp.get("v").and_then(|v| v.as_bool())), out["ret"].as_bool().unwrap()),
            "lampToggle" => assert_eq!(s.lamp_toggle(), out["ret"].as_bool().unwrap()),
            _ => assert_eq!(s.brighter(), out["ret"].as_f64().unwrap()),
        }
        let st = &out["state"];
        assert_eq!(s.state.deployed, st["deployed"].as_bool().unwrap());
        assert_eq!(s.state.lamp, st["lamp"].as_bool().unwrap());
        nums(
            &mut c,
            &format!("step-{k}.k/bril"),
            &[s.state.k, s.state.bril],
            &Value::Array(vec![st["k"].clone(), st["bril"].clone()]),
            Tol::EXACT,
        );
        uniforms(&mut c, &format!("step-{k}"), &s, &out["uniforms"]);
        check_objects(
            &format!("step-{k}"),
            &mut md,
            out["objects"].as_array().unwrap(),
            false,
            &mut pair,
            &mut c,
            &mut t,
        );
        k += 1;
    }
    let mats = g.case("materials")["output"]["materials"].as_array().unwrap();
    let mut tex = TexMap::default();
    let mut mc = Count::default();
    for (ji, key) in &pair {
        mc.add(check_material(
            &format!("{key} (JS #{ji})"),
            md.material(key).unwrap(),
            &mats[*ji as usize],
            &mut tex,
            &same_patch,
        ));
    }
    assert_eq!(pair.len(), mats.len(), "every material the meshes use");
    println!("sight: {k} steps, values {}; materials {}", c.share(), mc.share());
}
