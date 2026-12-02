//! chunkgen.js buildGeo / buildChunk against the JS (native/golden/models/world-chunks.json, exporter
//! tools/golden/models/world-chunks.mjs): the control zone's pieces as life.js builds them at start, then streamed
//! chunks of the wild lands, replayed in the JS order on one fresh generator. Every Geo build hash-equal, the wires and
//! tree arrays hash-equal, the dyn lists within Tol::DEFAULT (positions from cos / sin of a yaw), the road count after
//! each step equal.

mod common;

use common::Tally;
use ngc_golden::{Golden, Tol, Value, sha256_hex};
use ngc_models_world::chunkgen::{
    ChunkGeo, Cond, Opts, Which3, apply_ruins, build_chunk, build_geo, collapse, zone_content,
};
use ngc_world::net::Net;
use std::collections::HashMap;

fn f32_bytes(a: &[f32]) -> Vec<u8> {
    a.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn arr_ok(t: &mut Tally, label: &str, bytes: Option<Vec<u8>>, want: &Value) {
    match bytes {
        None => t.check(want.is_null(), || format!("{label}: absent, want {want}")),
        Some(b) => t.check(!want.is_null() && sha256_hex(&b) == want["sha"].as_str().unwrap(), || {
            format!("{label}: differs ({} bytes)", b.len())
        }),
    }
}

fn rows_ok<const N: usize>(t: &mut Tally, label: &str, rows: &[[f64; N]], want: &Value, stats: &mut (usize, usize)) {
    let w = want.as_array().unwrap();
    if rows.len() != w.len() {
        t.check(false, || format!("{label}: {} rows, want {}", rows.len(), w.len()));
        return;
    }
    for (k, (row, wr)) in rows.iter().zip(w).enumerate() {
        for (j, v) in row.iter().enumerate() {
            let wv = &wr[j];
            stats.0 += 1;
            let ok = if wv.is_null() { v.is_nan() } else { Tol::DEFAULT.ok(*v, wv.as_f64().unwrap()) };
            if ok && (wv.is_null() || *v == wv.as_f64().unwrap()) {
                stats.1 += 1;
            }
            t.check(ok, || format!("{label}[{k}][{j}]: {v} vs {wv}"));
        }
    }
}

fn check(t: &mut Tally, name: &str, c: &ChunkGeo, out: &Value, net: &Net, stats: &mut (usize, usize)) {
    t.cases += 1;
    t.geo(&format!("{name} near"), &c.near, &out["near"]);
    t.geo(&format!("{name} far"), &c.far, &out["far"]);
    t.geo(&format!("{name} gnear"), &c.gnear, &out["gnear"]);
    t.geo(&format!("{name} gfar"), &c.gfar, &out["gfar"]);
    t.geo(&format!("{name} detail"), &c.detail, &out["detail"]);
    arr_ok(t, &format!("{name} wires"), Some(f32_bytes(&c.wires)), &out["wires"]);
    arr_ok(t, &format!("{name} forest"), c.forest.as_ref().map(|a| f32_bytes(a)), &out["forest"]);
    arr_ok(t, &format!("{name} kinds"), c.kinds.clone(), &out["kinds"]);
    arr_ok(t, &format!("{name} scrub"), c.scrub.as_ref().map(|a| f32_bytes(a)), &out["scrub"]);
    arr_ok(t, &format!("{name} vtrees"), c.vtrees.as_ref().map(|a| f32_bytes(a)), &out["vtrees"]);
    arr_ok(t, &format!("{name} vkinds"), c.vkinds.clone(), &out["vkinds"]);
    t.check(c.forest_trees as u64 == out["forestTrees"].as_u64().unwrap(), || format!("{name}: forestTrees"));
    let d = &out["dyn"];
    rows_ok(t, &format!("{name} doors"), &c.dyn_.doors, &d["doors"], stats);
    rows_ok(t, &format!("{name} chimneys"), &c.dyn_.chimneys, &d["chimneys"], stats);
    rows_ok(t, &format!("{name} moorings"), &c.dyn_.moorings, &d["moorings"], stats);
    rows_ok(t, &format!("{name} pastures"), &c.dyn_.pastures, &d["pastures"], stats);
    rows_ok(t, &format!("{name} lights"), &c.dyn_.lights, &d["lights"], stats);
    rows_ok(t, &format!("{name} masts"), &c.dyn_.masts, &d["masts"], stats);
    let wb = d["bld"].as_array().unwrap();
    t.check(wb.len() == c.dyn_.bld.len(), || format!("{name}: {} buildings, want {}", c.dyn_.bld.len(), wb.len()));
    for (b, w) in c.dyn_.bld.iter().zip(wb) {
        let rng =
            |a: [usize; 2], w: &Value| a[0] as u64 == w[0].as_u64().unwrap() && a[1] as u64 == w[1].as_u64().unwrap();
        t.check(b.k == w["k"].as_str().unwrap() && b.t == w["t"].as_str().unwrap(), || {
            format!("{name}: building {} vs {}", b.k, w["k"])
        });
        t.check(rng(b.n, &w["n"]) && rng(b.f, &w["f"]) && rng(b.dd, &w["dd"]), || {
            format!(
                "{name}: building {} ranges {:?} {:?} {:?} vs {} {} {}",
                b.k, b.n, b.f, b.dd, w["n"], w["f"], w["dd"]
            )
        });
        rows_ok(
            t,
            &format!("{name} bld {}", b.k),
            &[[b.x, b.y, b.z, b.yaw, b.w, b.d, b.h, b.dz]],
            &Value::Array(vec![w["p"].clone()]),
            stats,
        );
    }
    t.check(net.roads.len() as u64 == out["roads"].as_u64().unwrap(), || {
        format!("{name}: {} roads after, want {}", net.roads.len(), out["roads"])
    });
}

#[test]
fn chunks_match_the_js() {
    let gold = Golden::load("models/world-chunks.json");
    let mut net = Net::new();
    let mut t = Tally::default();
    let mut stats = (0usize, 0usize);
    let t0 = std::time::Instant::now();
    let pieces = net.zone_items(&|n: &mut Net, x, z| n.island_h(x, z));
    let mut tris = Vec::new();
    let mut last: Option<ChunkGeo> = None;
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        let input = &case["input"];
        let out = &case["output"];
        if name.starts_with("ruins/") {
            // life.js applyRuins twice on the chunk just built: a third destroyed, a third damaged (by key)
            let mut c = last.take().unwrap();
            let mut conds: HashMap<String, Cond> = HashMap::new();
            for (k, b) in c.dyn_.bld.iter().enumerate() {
                conds.entry(b.k.clone()).or_insert([Cond::Destroyed, Cond::Damaged, Cond::Intact][k % 3]);
            }
            let mut gone = vec![false; c.dyn_.bld.len()];
            for pass in ["ruins", "again"] {
                let (g, cuts) = apply_ruins(&c.dyn_.bld, |k| conds[k], &mut gone);
                for (w, a, b) in cuts {
                    let pos = match w {
                        Which3::Near => &mut c.near.pos,
                        Which3::Far => &mut c.far.pos,
                        Which3::Detail => &mut c.detail.pos,
                    };
                    collapse(pos, a, b);
                }
                t.geo(&format!("{name} {pass}"), g.as_ref().unwrap(), &out[pass]);
            }
            arr_ok(&mut t, &format!("{name} near collapsed"), Some(f32_bytes(&c.near.pos)), &out["near"]);
            arr_ok(&mut t, &format!("{name} far collapsed"), Some(f32_bytes(&c.far.pos)), &out["far"]);
            arr_ok(&mut t, &format!("{name} detail collapsed"), Some(f32_bytes(&c.detail.pos)), &out["detail"]);
            t.cases += 1;
            continue;
        }
        let c = if name.starts_with("zone/") {
            let piece = &pieces[input["piece"].as_u64().unwrap() as usize];
            assert_eq!(piece.id, input["id"].as_i64().unwrap(), "{name}");
            let mut content = zone_content(&net, piece);
            t.check(
                content.items.len() as u64 == input["items"].as_u64().unwrap()
                    && content.discs.len() as u64 == input["discs"].as_u64().unwrap(),
                || format!("{name}: content"),
            );
            build_geo(
                &mut net,
                &mut content,
                &mut |n: &mut Net, x, z| n.island_h(x, z),
                &Opts { lat: 2.5, nat_trees: true, arch: true, nature: false },
            )
        } else {
            let opts = Opts {
                nature: input["nature"].as_bool().unwrap(),
                arch: input["arch"].as_bool().unwrap(),
                nat_trees: false,
                lat: 0.0,
            };
            let (content, c) = build_chunk(
                &mut net,
                input["ci"].as_i64().unwrap(),
                input["cj"].as_i64().unwrap(),
                &mut |n: &mut Net, x, z| n.island_h(x, z),
                &opts,
            );
            t.check(
                content.items.len() as u64 == input["items"].as_u64().unwrap()
                    && content.roads.len() as u64 == input["roads"].as_u64().unwrap(),
                || format!("{name}: content {} items {} roads", content.items.len(), content.roads.len()),
            );
            c
        };
        check(&mut t, name, &c, out, &net, &mut stats);
        let model = c.to_model(name.starts_with("zone/"));
        let nonempty = [&c.near, &c.far, &c.gnear, &c.gfar, &c.detail].iter().filter(|b| b.tris > 0).count()
            + usize::from(!c.wires.is_empty());
        t.check(model.meshes().len() == nonempty, || format!("{name}: model meshes {}", model.meshes().len()));
        tris.push((
            name.to_string(),
            c.near.tris,
            c.far.tris,
            c.gnear.tris,
            c.gfar.tris,
            c.detail.tris,
            c.near.pos.len() / 3
                + c.far.pos.len() / 3
                + c.gnear.pos.len() / 3
                + c.gfar.pos.len() / 3
                + c.detail.pos.len() / 3,
        ));
        last = Some(c);
    }
    println!(
        "dyn and building records: {} values, {} bit-identical ({:.2} %)",
        stats.0,
        stats.1,
        100.0 * stats.1 as f64 / stats.0.max(1) as f64
    );
    for (n, a, b, c, d, e, v) in tris.iter().filter(|r| r.0.starts_with("chunk/") || r.0.starts_with("zone/0")) {
        println!("  {n}: near {a}, far {b}, ground near {c}, ground far {d}, detail {e} triangles; {v} vertices");
    }
    println!("replay {:.2} s", t0.elapsed().as_secs_f64());
    t.finish("world-chunks");
}
