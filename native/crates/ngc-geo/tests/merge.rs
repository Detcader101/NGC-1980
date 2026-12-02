//! renderkit/merge.js (geometry side) against the JS: native/golden/geo/merge.json (exporter: tools/golden/geo/merge.mjs).
//! The grouping, names, frames, counts, part lists, keys and check() must be identical; the merged geometries (part
//! rotations: sines upstream) hash equal or, failing that, match value by value at Tol::F32 with the share printed.

mod common;

use common::{Tally, check_geometry};
use ngc_core::three::{Euler, Graph, ObjId, Order, Vector3};
use ngc_geo::merge::{
    MergeOpts, MeshPart, SMALL_CLASSES, Scene, SizeClass, check, key_of, merge_static, mover_rx, unit_mover,
};
use ngc_geo::primitives::{box_geometry, cylinder_geometry, plane_geometry, sphere_geometry};
use ngc_geo::{Array, BufferAttribute, BufferGeometry};
use ngc_golden::{Golden, Value, f64_of, f64s};
use std::collections::HashSet;

fn geo(s: &Value) -> BufferGeometry {
    let a = s.as_array().unwrap();
    let n = |i: usize| f64_of(&a[i]);
    match a[0].as_str().unwrap() {
        "box" => box_geometry(n(1), n(2), n(3)),
        "cyl" => cylinder_geometry(n(1), n(2), n(3), n(4)),
        "sphere" => sphere_geometry(n(1), n(2), n(3)),
        "plane-ni" => plane_geometry(n(1), n(2), 2.0, 2.0).to_non_indexed(),
        "box-col" => {
            let mut g = box_geometry(n(1), n(2), n(3));
            let c: Vec<u8> = (0..g.vertex_count() * 3).map(|i| ((i * 37) % 256) as u8).collect();
            g.set_attribute("color", BufferAttribute::new(Array::U8(c), 3, true));
            g
        }
        k => panic!("{k}"),
    }
}

fn build(nodes: &Value) -> (Graph, Scene, Vec<ObjId>) {
    let mut g = Graph::new();
    let mut sc = Scene::default();
    let mut ids = Vec::new();
    for n in nodes.as_array().unwrap() {
        let id = g.create();
        let o = &mut g[id];
        o.name = n["name"].as_str().unwrap().to_string();
        let p = f64s(&n["pos"]);
        o.position = Vector3::new(p[0], p[1], p[2]);
        let r = f64s(&n["rot"]);
        o.set_rotation(Euler::new(r[0], r[1], r[2], Order::XYZ));
        let s = f64s(&n["scale"]);
        o.scale = Vector3::new(s[0], s[1], s[2]);
        o.visible = n["visible"].as_bool().unwrap();
        o.matrix_auto_update = n["mau"].as_bool().unwrap();
        if !o.matrix_auto_update {
            o.update_matrix();
        }
        if !n["geo"].is_null() {
            let mut gg = geo(&n["geo"]);
            if let Some(dr) = n.get("dr") {
                let d = f64s(dr);
                gg.set_draw_range(d[0], d[1]);
            }
            sc.meshes.insert(
                id,
                MeshPart {
                    geometry: gg,
                    material: format!("m{}", f64_of(&n["mat"])),
                    render_order: f64_of(&n["ro"]),
                    eligible: true,
                },
            );
        }
        if n.get("noMerge").and_then(|v| v.as_bool()) == Some(true) {
            sc.no_merge.insert(id);
        }
        if let Some(h) = n.get("heat") {
            sc.heat.insert(id, f64_of(h));
        }
        let parent = f64_of(&n["parent"]);
        if parent >= 0.0 {
            g.add(ids[parent as usize], id);
        }
        ids.push(id);
    }
    (g, sc, ids)
}

#[test]
fn merge_static_matches_js() {
    let gold = Golden::load("geo/merge.json");
    let mut tally = Tally::default();
    for c in gold.cases().filter(|c| c["name"] != "MOVER_RX") {
        let name = c["name"].as_str().unwrap();
        let input = &c["input"];
        let (mut g, mut sc, ids) = build(&input["nodes"]);
        let root = ids[0];
        let classes: Vec<SizeClass> = match input["classes"].as_array() {
            None => SMALL_CLASSES.to_vec(),
            Some(a) => a.iter().map(|c| SizeClass { r: f64_of(&c["r"]), far: f64_of(&c["far"]) }).collect(),
        };
        let unit = input["mode"] == "unit";
        let refs: HashSet<ObjId> = input
            .get("refs")
            .map(|r| f64s(r).iter().map(|&i| ids[i as usize]).filter(|&i| i != root).collect())
            .unwrap_or_default();
        let sc_ro = sc.clone();
        let static_movers = |gr: &Graph, n: ObjId| mover_rx(&gr[n].name);
        let unit_movers = |gr: &Graph, n: ObjId| unit_mover(gr, &sc_ro, &refs, n);
        let keep = |m: ObjId| refs.contains(&m);
        let opts = MergeOpts {
            movers: if unit { &unit_movers } else { &static_movers },
            keep: if unit { Some(&keep) } else { None },
            min_parts: f64_of(&input["minParts"]) as usize,
            name: match name {
                "mergeStatic" => "jeep",
                "mergeStatic-noclass-min3" => "jeep2",
                "mergeStatic-classes" => "jeep3",
                _ => "unit",
            }
            .to_string(),
            classes: &classes,
            learned: None,
        };
        let rec = merge_static(&mut g, &mut sc, root, &opts);
        let out = &c["output"];
        assert_eq!(rec.draws_before as u64, out["before"].as_u64().unwrap(), "{name}: draws before");
        assert_eq!(rec.draws_after as u64, out["after"].as_u64().unwrap(), "{name}: draws after");
        assert_eq!(rec.small as u64, out["small"].as_u64().unwrap(), "{name}: small");
        assert_eq!(rec.frozen as u64, out["frozen"].as_u64().unwrap(), "{name}: frozen");
        let idx = |o: ObjId| ids.iter().position(|&x| x == o).map_or(-1.0, |k| k as f64);
        let parts: Vec<f64> = rec.parts.iter().map(|&p| idx(p)).collect();
        assert_eq!(parts, f64s(&out["parts"]), "{name}: parts");
        let wm = out["merged"].as_array().unwrap();
        assert_eq!(rec.merged.len(), wm.len(), "{name}: merged count");
        for (m, w) in rec.merged.iter().zip(wm) {
            assert_eq!(m.name, w["name"].as_str().unwrap(), "{name}: merged name");
            assert_eq!(idx(m.frame), f64_of(&w["frame"]), "{name}: {} frame", m.name);
            assert_eq!(m.render_order, f64_of(&w["ro"]), "{name}: {} renderOrder", m.name);
            assert_eq!(m.heat, w["heat"].as_f64(), "{name}: {} heat", m.name);
            assert_eq!(m.parts.len() as u64, w["n"].as_u64().unwrap(), "{name}: {} parts", m.name);
            tally.add(check_geometry(&format!("{name}/{}", m.name), &m.geometry, &w["geo"], false));
        }
        let keys: Vec<String> =
            ids.iter().map(|&o| if o == root { String::new() } else { key_of(&g, o, root) }).collect();
        let wkeys: Vec<String> =
            out["keys"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
        assert_eq!(keys, wkeys, "{name}: keys");
        if let Some(wc) = out.get("check") {
            g[ids[2]].position.x += 0.01;
            g[ids[9]].visible = false;
            let got: Vec<(String, String)> =
                check(&g, &sc, &rec, root).into_iter().map(|(p, w)| (p, w.to_string())).collect();
            let want: Vec<(String, String)> = wc
                .as_array()
                .unwrap()
                .iter()
                .map(|b| (b["part"].as_str().unwrap().to_string(), b["why"].as_str().unwrap().to_string()))
                .collect();
            assert_eq!(got, want, "{name}: check()");
            println!("{name}: check() -> {got:?}");
        }
        println!(
            "{name}: {} merged draws ({} parts, before {} after {})",
            rec.merged.len(),
            rec.parts.len(),
            rec.draws_before,
            rec.draws_after
        );
    }
    println!("{}", tally.summary("merged geometries"));
}

#[test]
fn mover_rx_matches_js() {
    let gold = Golden::load("geo/merge.json");
    let c = gold.case("MOVER_RX");
    let names: Vec<&str> = c["input"]["names"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    let got: Vec<f64> = names.iter().map(|n| if mover_rx(n) { 1.0 } else { 0.0 }).collect();
    assert_eq!(got, f64s(&c["output"]["v"]));
    println!("MOVER_RX: {} names identical", names.len());
}
