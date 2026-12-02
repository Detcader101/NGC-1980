//! ships.js's own builds (buildGun, the shipyard, buildRubble, addLiftFans) against
//! tools/golden/models/naval-ships.mjs: per model the tree (names, types, parents, visibility, render order, world
//! matrices), every geometry's hashes, the material table (paired by first use, both ways), then what war.js does to
//! them, step by step.

mod common;

use common::{Count, TexMap, check_geometry, check_material, same_patch, totals};
use ngc_core::rng::Mulberry32;
use ngc_core::three::ObjId;
use ngc_geo::Model;
use ngc_golden::{Golden, Tol, Value, f64s};
use ngc_models_naval::warships::{
    FAN_POS, LiftFan, add_lift_fans, build_gun, build_rubble, build_shipyard, carrier, fans_fall, fans_spin,
    fans_unfold,
};
use std::collections::HashMap;

fn golden() -> &'static Golden {
    static G: std::sync::OnceLock<Golden> = std::sync::OnceLock::new();
    G.get_or_init(|| Golden::load("models/naval-ships.json"))
}

/// JS material index <-> Rust key, one to one.
#[derive(Default)]
struct Pairing {
    js: HashMap<u64, String>,
    rs: HashMap<String, u64>,
}
impl Pairing {
    fn pair(&mut self, l: &str, j: u64, r: &str) {
        let a = self.js.entry(j).or_insert_with(|| r.to_string()).clone();
        let b = *self.rs.entry(r.to_string()).or_insert(j);
        assert!(a == r && b == j, "{l}: JS material #{j} paired with {r}, earlier {a} / #{b}");
    }
}

/// The tree against a warwalk.mjs walk; on `full` also types, parents, render order and the geometry hashes.
fn walk(
    label: &str,
    md: &mut Model,
    rows: &[Value],
    geos: Option<&[Value]>,
    p: &mut Pairing,
    c: &mut Count,
) -> (usize, usize) {
    let root = md.root;
    md.graph.update_matrix_world(root, true);
    let list: Vec<ObjId> = md.graph.subtree(root);
    assert_eq!(list.len(), rows.len(), "{label}: object count");
    let (mut bufs, mut eq) = (0, 0);
    let mut diffs = Vec::new();
    for (i, (&o, w)) in list.iter().zip(rows).enumerate() {
        let l = format!("{label}#{i} {}", w["name"].as_str().unwrap());
        assert_eq!(md.graph[o].name, w["name"].as_str().unwrap(), "{l}: name");
        assert_eq!(md.graph[o].visible, w["visible"].as_bool().unwrap(), "{l}: visible");
        for (k, (x, y)) in md.graph[o].matrix_world.to_array().iter().zip(f64s(&w["m"])).enumerate() {
            c.num(&format!("{l}.m[{k}]"), *x, y, Tol::DEFAULT);
        }
        let part = md.scene.meshes.get(&o);
        if let Some(geos) = geos {
            assert_eq!(if part.is_some() { "Mesh" } else { "Group" }, w["type"].as_str().unwrap(), "{l}: type");
            let parent = md.graph[o].parent().and_then(|q| list.iter().position(|&x| x == q)).map_or(-1, |x| x as i64);
            assert_eq!(parent, w["parent"].as_i64().unwrap(), "{l}: parent");
            assert_eq!(part.map_or(0.0, |p| p.render_order), w["renderOrder"].as_f64().unwrap(), "{l}: renderOrder");
            if let Some(pp) = part {
                let (n, e) = check_geometry(&l, &pp.geometry, &geos[w["geo"].as_u64().unwrap() as usize], &mut diffs);
                bufs += n;
                eq += e;
            }
        }
        if let Some(pp) = part {
            p.pair(&l, w["mat"].as_u64().unwrap(), &pp.material);
        }
    }
    assert!(diffs.is_empty(), "{label}: {diffs:?}");
    (bufs, eq)
}

fn colours(label: &str, md: &Model, p: &Pairing, want: &[Value], c: &mut Count) {
    for (j, r) in &p.js {
        let m = md.material(r).unwrap();
        let w = &want[*j as usize];
        for (x, y) in m.color.to_array().iter().zip(f64s(&w["color"])) {
            c.num(&format!("{label} {r}.color"), *x, y, Tol::DEFAULT);
        }
        c.num(&format!("{label} {r}.opacity"), m.opacity, w["opacity"].as_f64().unwrap(), Tol::DEFAULT);
    }
}

/// Build case, steps (each `step(k, input)` applied to the model before the walk), material table.
fn check(key: &str, md: &mut Model, mut step: impl FnMut(&mut Model, usize, &Value)) {
    let g = golden();
    let b = &g.case(&format!("{key}-build"))["output"];
    let mut p = Pairing::default();
    let mut c = Count::default();
    let (bufs, eq) =
        walk(key, md, b["objects"].as_array().unwrap(), Some(b["geometries"].as_array().unwrap()), &mut p, &mut c);
    assert_eq!(bufs, eq, "{key}: geometry buffers hash-equal");
    let mut sc = Count::default();
    let mut mc = Count::default();
    let mut k = 0;
    while let Some(cs) = g.cases().find(|x| x["name"].as_str() == Some(&format!("{key}-step-{k}"))) {
        step(md, k, &cs["input"]);
        walk(key, md, cs["output"]["objects"].as_array().unwrap(), None, &mut p, &mut sc);
        colours(key, md, &p, cs["output"]["materials"].as_array().unwrap(), &mut mc);
        k += 1;
    }
    let mw = &g.case(&format!("{key}-materials"))["output"]["materials"];
    let mut tex = TexMap::default();
    let mut tc = Count::default();
    for (j, r) in &p.js {
        tc.add(check_material(&format!("{key} {r}"), md.material(r).unwrap(), &mw[*j as usize], &mut tex, &same_patch));
    }
    println!(
        "{key}: {eq} / {bufs} buffers hash-equal; matrices {}; {k} steps: matrices {}, colours {}; {} materials: {}",
        c.share(),
        sc.share(),
        mc.share(),
        p.js.len(),
        tc.share()
    );
    println!("{key} totals: {}", totals(md));
}

#[test]
fn guns_against_the_js() {
    for (side, s) in [(0u8, 1.0), (1, 1.0), (2, 1.6)] {
        let mut gun = build_gun(side, s);
        let (yaw, pitch) = (gun.yaw, gun.pitch);
        check(&format!("gun-{side}"), &mut gun.model, |md, _, i| {
            let (y, p) = (i["yaw"].as_f64().unwrap(), i["pitch"].as_f64().unwrap());
            let mut e = md.graph[yaw].rotation();
            e.y = y;
            md.graph[yaw].set_rotation(e);
            let mut e = md.graph[pitch].rotation();
            e.x = p;
            md.graph[pitch].set_rotation(e);
        });
    }
}

#[test]
fn shipyard_against_the_js() {
    let mut y = build_shipyard(2);
    let inp = &golden().case("shipyard-build")["input"];
    assert_eq!((y.h, y.r), (inp["h"].as_f64().unwrap(), inp["r"].as_f64().unwrap()));
    // (the steps go through the Shipyard methods: the model is lent back to it for each)
    let mut model = std::mem::take(&mut y.model);
    check("shipyard", &mut model, |md, _, i| {
        y.model = std::mem::take(md);
        if let Some(b) = i.get("bship") {
            y.set_progress(b.as_f64().unwrap());
        } else {
            y.set_side(i["side"].as_u64().unwrap() as u8);
        }
        *md = std::mem::take(&mut y.model);
    });
}

#[test]
fn rubble_against_the_js() {
    let inp = &golden().case("rubble-build")["input"];
    let mut rng = Mulberry32::new(inp["seed"].as_u64().unwrap() as u32);
    let mut n = 0u64;
    let mut md = build_rubble(inp["r"].as_f64().unwrap(), &mut || {
        n += 1;
        rng.next_f64()
    });
    assert_eq!(n, inp["random"].as_u64().unwrap(), "Math.random draws");
    check("rubble", &mut md, |_, _, _| {});
}

#[test]
fn lift_fans_against_the_js() {
    let inp = &golden().case("liftfans-build")["input"];
    for (a, w) in FAN_POS.iter().zip(inp["FAN_POS"].as_array().unwrap()) {
        assert_eq!(a.to_vec(), f64s(w));
    }
    assert_eq!(
        (carrier::L, carrier::W, carrier::DECK),
        (
            inp["CARRIER"]["L"].as_f64().unwrap(),
            inp["CARRIER"]["W"].as_f64().unwrap(),
            inp["CARRIER"]["DECK"].as_f64().unwrap()
        )
    );
    let mut md = Model::new();
    let root = md.root;
    let fans: Vec<LiftFan> = add_lift_fans(&mut md, root);
    check("liftfans", &mut md, |md, _, i| {
        if let Some(r) = i.get("refit") {
            fans_unfold(md, &fans, r.as_f64().unwrap());
        } else if let Some(dt) = i.get("fall") {
            fans_fall(md, &fans, dt.as_f64().unwrap());
        } else {
            fans_spin(md, &fans, i["dt"].as_f64().unwrap(), i["spin"].as_f64().unwrap(), i["liftV"].as_f64().unwrap());
        }
    });
}
