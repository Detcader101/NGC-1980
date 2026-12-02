//! world/structures.js against the JS (native/golden/models/world-structures.json, exporter
//! tools/golden/models/world-structures.mjs): every object of each build in traverse order (type, parent, visibility,
//! world matrix), every mesh's attributes hash-equal, its material, the LOD levels.

mod common;

use ngc_geo::{MaterialKind, Model, Side};
use ngc_golden::{Golden, Tol, Value};
use ngc_models_world::structures::{
    FactionStructure, FenceIsland, build_aa_site, build_faction_structure, build_pad_dressing, build_rw_pylon,
    build_shaft_collar, reset_site_seed,
};

fn check(name: &str, md: &mut Model, want: &Value, fails: &mut Vec<String>, n: &mut (usize, usize, usize)) {
    let root = md.root;
    md.graph.update_matrix_world(root, true);
    let list = md.graph.subtree(root);
    let w = want.as_array().unwrap();
    if list.len() != w.len() {
        fails.push(format!("{name}: {} objects, want {}", list.len(), w.len()));
        return;
    }
    for (k, (&o, wo)) in list.iter().zip(w).enumerate() {
        let lod = md.lods.iter().find(|(l, _)| *l == o);
        let is_mesh = md.scene.meshes.contains_key(&o);
        let ty = if is_mesh {
            "Mesh"
        } else if lod.is_some() {
            "LOD"
        } else {
            "Group"
        };
        if ty != wo["type"].as_str().unwrap() {
            fails.push(format!("{name}[{k}]: {ty} vs {}", wo["type"]));
            continue;
        }
        let parent = md.graph[o]
            .parent()
            .map(|p| list.iter().position(|&q| q == p).unwrap() as i64)
            .filter(|_| o != root)
            .unwrap_or(-1);
        if parent != wo["parent"].as_i64().unwrap() || md.graph[o].visible != wo["visible"].as_bool().unwrap() {
            fails.push(format!("{name}[{k}]: parent / visible"));
        }
        for (j, v) in md.graph[o].matrix_world.elements.iter().enumerate() {
            n.0 += 1;
            let wv = wo["world"][j].as_f64().unwrap();
            if *v == wv {
                n.1 += 1;
            } else if !Tol::DEFAULT.ok(*v, wv) {
                fails.push(format!("{name}[{k}]: matrixWorld[{j}] {v} vs {wv}"));
            }
        }
        if let Some((_, levels)) = lod {
            let wl = wo["levels"].as_array().unwrap();
            let ok = levels.len() == wl.len()
                && levels.iter().zip(wl).all(|((ob, d), x)| {
                    list.iter().position(|q| q == ob).unwrap() as u64 == x[0].as_u64().unwrap()
                        && *d == x[1].as_f64().unwrap()
                });
            if !ok {
                fails.push(format!("{name}[{k}]: LOD levels"));
            }
        }
        if is_mesh {
            let part = &md.scene.meshes[&o];
            n.2 += 1;
            fails.extend(common::buffer_geo_diff(&format!("{name}[{k}]"), &part.geometry, &wo["geo"]));
            let mat = md.material(&part.material).unwrap();
            let wm = &wo["material"];
            let kind = match mat.kind {
                MaterialKind::Standard => "MeshStandardMaterial",
                MaterialKind::Lambert => "MeshLambertMaterial",
                MaterialKind::Basic => "MeshBasicMaterial",
                _ => "?",
            };
            let side = match mat.side {
                Side::Front => "front",
                Side::Back => "back",
                Side::Double => "double",
            };
            let key = wm["key"].as_str().unwrap();
            let key_ok = if key.starts_with("onBeforeCompile") {
                mat.patches.is_empty()
            } else {
                mat.patches.first().map(String::as_str) == Some(key)
            };
            let col = wm["color"].as_array().unwrap();
            let mut ok = kind == wm["type"].as_str().unwrap()
                && side == wm["side"].as_str().unwrap()
                && mat.vertex_colors == wm["vertexColors"].as_bool().unwrap()
                && mat.name == wm["name"].as_str().unwrap()
                && key_ok
                && [mat.color.r, mat.color.g, mat.color.b]
                    .iter()
                    .zip(col)
                    .all(|(a, b)| Tol::DEFAULT.ok(*a, b.as_f64().unwrap()));
            ok = ok
                && mat.transparent == wm["transparent"].as_bool().unwrap()
                && mat.depth_write == wm["depthWrite"].as_bool().unwrap()
                && mat.alpha_test == wm["alphaTest"].as_f64().unwrap();
            match (&mat.map, wm.get("map")) {
                (None, None) => {}
                (Some(name), Some(wmap)) => {
                    let t = md.texture(name).expect("the map's texture");
                    ok = ok
                        && t.width as u64 == wmap["w"].as_u64().unwrap()
                        && t.height as u64 == wmap["h"].as_u64().unwrap()
                        && ngc_golden::sha256_hex(&t.data) == wmap["sha"].as_str().unwrap()
                        && t.generate_mipmaps == wmap["mips"].as_bool().unwrap()
                        && t.srgb == wmap["srgb"].as_bool().unwrap();
                }
                _ => ok = false,
            }
            if kind == "MeshStandardMaterial" {
                ok = ok
                    && mat.roughness == wm["roughness"].as_f64().unwrap()
                    && mat.metalness == wm["metalness"].as_f64().unwrap();
            }
            if !ok {
                fails.push(format!("{name}[{k}]: material {} {:?} vs {wm}", mat.key, mat.patches));
            }
        }
    }
}

#[test]
fn site_dressing_matches_the_js() {
    let gold = Golden::load("models/world-structures.json");
    let mut fails = Vec::new();
    let mut n = (0, 0, 0);
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let objects = &case["output"]["objects"];
        if let Some(r0) = name.strip_prefix("padDressing/") {
            let mut p = build_pad_dressing(r0.parse().unwrap());
            check(name, &mut p.model, objects, &mut fails, &mut n);
        } else if name.starts_with("shaftCollar/") {
            let mut c = build_shaft_collar(input["holeR"].as_f64().unwrap());
            check(name, &mut c.model, objects, &mut fails, &mut n);
        } else if name == "rwPylon" {
            let mut p = build_rw_pylon();
            check(name, &mut p.model, objects, &mut fails, &mut n);
            let t = &case["output"]["tops"];
            assert!(
                p.tops.iter().zip(t.as_array().unwrap()).all(|(a, b)| (0..3).all(|j| a[j] == b[j].as_f64().unwrap()))
            );
        }
    }
    // the faction structures: the HQ on each side from a fresh counter, then its script
    reset_site_seed();
    let mut built: Vec<FactionStructure> = Vec::new();
    let mut steps_n = (0usize, 0usize);
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let out = &case["output"];
        if !name.starts_with("faction/") {
            continue;
        }
        if !name.ends_with("/script") {
            let mut fs_ =
                build_faction_structure(input["kind"].as_str().unwrap(), input["side"].as_u64().unwrap() as u8);
            check(name, &mut fs_.model, &out["objects"], &mut fails, &mut n);
            if fs_.h != out["h"].as_f64().unwrap()
                || fs_.r != out["r"].as_f64().unwrap()
                || (fs_.stack_tops.is_none() != out["stackTops"].is_null())
            {
                fails.push(format!("{name}: h / r / stackTops"));
            }
            built.push(fs_);
            continue;
        }
        let fs_ = built.last_mut().unwrap();
        let pos = input["position"].as_array().unwrap();
        let (gx, gy, gz) = (pos[0].as_f64().unwrap(), pos[1].as_f64().unwrap(), pos[2].as_f64().unwrap());
        let root = fs_.model.root;
        fs_.model.graph[root].position = ngc_core::three::Vector3::new(gx, gy, gz);
        for (k, (st, want)) in
            input["steps"].as_array().unwrap().iter().zip(out["steps"].as_array().unwrap()).enumerate()
        {
            let a = st.as_array().unwrap();
            match a[0].as_str().unwrap() {
                "tick" => fs_.tick(a[1].as_f64().unwrap(), a[2].as_f64().unwrap(), gx, gz),
                "onHp" => fs_.on_hp(a[1].as_f64().unwrap()),
                "setState" => fs_.set_state(a[1].as_str().unwrap()),
                "setSide" => fs_.set_side(a[1].as_u64().unwrap() as u8),
                o => panic!("step {o}"),
            }
            let md = &mut fs_.model;
            md.graph.update_matrix_world(root, true);
            let list = md.graph.subtree(root);
            for (j, &o) in list.iter().enumerate() {
                if md.graph[o].visible != want["vis"][j].as_bool().unwrap() {
                    fails.push(format!("{name} step {k}: object {j} visible"));
                }
                for (q, v) in md.graph[o].matrix_world.elements.iter().enumerate() {
                    let wv = want["world"][j][q].as_f64().unwrap();
                    steps_n.0 += 1;
                    if *v == wv {
                        steps_n.1 += 1;
                    } else if !Tol::DEFAULT.ok(*v, wv) {
                        fails.push(format!("{name} step {k}: object {j} matrixWorld[{q}] {v} vs {wv}"));
                    }
                }
            }
            let team = md.material(&fs_.team).unwrap().color;
            let glow_key = md.scene.meshes[&fs_.glow].material.clone();
            let glow = md.material(&glow_key).unwrap().color;
            let wt = want["team"].as_array().unwrap();
            let wg = want["glow"].as_array().unwrap();
            let col_ok = |c: ngc_core::three::Color, w: &Vec<Value>| {
                [c.r, c.g, c.b].iter().zip(w).all(|(a, b)| Tol::DEFAULT.ok(*a, b.as_f64().unwrap()))
            };
            if !col_ok(team, wt) || !col_ok(glow, wg) {
                fails.push(format!("{name} step {k}: team {team:?} / glow {glow:?} vs {wt:?} / {wg:?}"));
            }
            let ws = &want["st"];
            let st_ok = fs_.st.side as u64 == ws["side"].as_u64().unwrap()
                && fs_.st.style == ws["style"].as_str().unwrap()
                && fs_.st.cond == ws["cond"].as_str().unwrap()
                && fs_.st.grow == ws["grow"].as_f64().unwrap()
                && fs_.st.had_rw == ws["hadRW"].as_bool().unwrap()
                && fs_.st.hp == ws["hp"].as_f64().unwrap();
            if !st_ok {
                fails.push(format!("{name} step {k}: state {:?} vs {ws}", fs_.st));
            }
        }
    }
    // the AA emplacements on islandH (a fresh generator)
    let mut net = ngc_world::net::Net::new();
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        if !name.starts_with("aaSite/") {
            continue;
        }
        let slots: Vec<[f64; 3]> = case["input"]["slots"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| [s[0].as_f64().unwrap(), s[1].as_f64().unwrap(), s[2].as_f64().unwrap()])
            .collect();
        let mut aa = build_aa_site(&mut |x, z| net.island_h(x, z), &slots);
        aa.set_side(255);
        check(name, &mut aa.model, &case["output"]["objects"], &mut fails, &mut n);
        for (k, side) in [1u8, 2, 0].into_iter().enumerate() {
            aa.set_side(side);
            let list = aa.model.graph.subtree(aa.model.root);
            for (j, &o) in list.iter().enumerate() {
                if aa.model.graph[o].visible != case["output"]["vis"][k][j].as_bool().unwrap() {
                    fails.push(format!("{name}: side {side} object {j} visible"));
                }
            }
        }
    }
    // the fences: structures 13 and 14 of the counter, attached to HOME ISLAND
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        if !name.starts_with("fence/") {
            continue;
        }
        let input = &case["input"];
        let at: Vec<f64> = input["at"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let pad: Vec<f64> = input["pad"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let others: Vec<(f64, f64, f64)> = input["others"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| (o[0].as_f64().unwrap(), o[1].as_f64().unwrap(), o[2].as_f64().unwrap()))
            .collect();
        let mut fs_ = build_faction_structure(input["kind"].as_str().unwrap(), input["side"].as_u64().unwrap() as u8);
        let root = fs_.model.root;
        fs_.model.graph[root].position = ngc_core::three::Vector3::new(at[0], at[1], at[2]);
        let mut e = fs_.model.graph[root].rotation();
        e.y = at[3];
        fs_.model.graph[root].set_rotation(e);
        let isl = FenceIsland { pad: Some((pad[0], pad[1], pad[2])), cave: false, others };
        assert!(fs_.add_fence(at[0], at[1], at[2], at[3], &isl, &mut |x, z| net.island_h(x, z)), "{name}: a fence");
        fs_.tick(0.016, 1.0, at[0], at[2]);
        check(name, &mut fs_.model, &case["output"]["objects"], &mut fails, &mut n);
    }
    println!("faction structures: {} script values, {} bit-identical", steps_n.0, steps_n.1);
    println!("world-structures: {} meshes hash-equal; world matrices {} values, {} bit-identical", n.2, n.0, n.1);
    for f in fails.iter().take(30) {
        println!("  FAIL {f}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
}
