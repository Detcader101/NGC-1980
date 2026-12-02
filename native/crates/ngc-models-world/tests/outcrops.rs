//! renderkit/outcrops.js against the JS (native/golden/models/nature-outcrops.json, exporter
//! tools/golden/models/nature-outcrops.mjs): the tiers, the 8 rock meshes (index, position, normal hash-equal), the
//! materials, and the placement script on a taped host sample().

mod common;

use ngc_golden::{Golden, Tol, Value, f32_le_bytes, sha256_hex};
use ngc_models_world::outcrops::{DEPTH_KEY, OUTCROP_TIERS, OcSample, Outcrops, V, outcrop_geos, rock_material};

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn tiers_meshes_and_materials_match_the_js() {
    let gold = Golden::load("models/nature-outcrops.json");
    let t = &gold.case("tiers")["output"];
    let order: Vec<&str> = t["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(order, OUTCROP_TIERS.iter().map(|t| t.name).collect::<Vec<_>>());
    for ot in OUTCROP_TIERS {
        let w = &t["tiers"][ot.name];
        assert_eq!((ot.r, ot.lod, ot.k), (f(&w["R"]), f(&w["lod"]), f(&w["k"])), "{}", ot.name);
    }
    let geos = outcrop_geos();
    let (mut equal, mut total) = (0, 0);
    let mut fails = Vec::new();
    for fog in [true, false] {
        let tag = if fog { "fog" } else { "plain" };
        let out = &gold.case(&format!("meshes/{tag}"))["output"];
        assert_eq!(out["root"].as_str().unwrap(), "rk-terrain-outcrops");
        assert!(out["sameNearMat"].as_bool().unwrap(), "one material per level");
        let meshes = out["meshes"].as_array().unwrap();
        assert_eq!(meshes.len(), V * 2);
        for (k, w) in meshes.iter().enumerate() {
            let (v, near) = (k / 2, k % 2 == 0);
            let g = &geos[v][k % 2];
            let d = common::buffer_geo_diff(&format!("{tag}/{v}/{}", if near { "near" } else { "far" }), g, &w["geo"]);
            total += 1;
            if d.is_empty() {
                equal += 1;
            } else {
                fails.extend(d);
            }
            let ix = g.index.as_ref().unwrap();
            assert_eq!(ix.array.type_name(), w["geo"]["index"]["type"].as_str().unwrap());
            assert_eq!((ix.count() / 3) as u64, w["tris"].as_u64().unwrap());
            assert_eq!(w["rkShadow"].as_str().unwrap(), if near { "both" } else { "receive" });
            assert!(!w["frustumCulled"].as_bool().unwrap() && !w["matrixAutoUpdate"].as_bool().unwrap());
            let mt = rock_material(near, fog);
            assert_eq!(w["material"]["type"].as_str().unwrap(), "MeshLambertMaterial");
            assert_eq!(mt.patches[0], w["material"]["key"].as_str().unwrap());
            assert_eq!(w["material"]["side"].as_str().unwrap(), "front");
            assert!(!w["material"]["vertexColors"].as_bool().unwrap() && !mt.vertex_colors);
            for c in 0..3 {
                assert_eq!(f(&w["material"]["color"][c]), [mt.color.r, mt.color.g, mt.color.b][c]);
            }
            assert_eq!(w["depth"]["key"].as_str().unwrap(), DEPTH_KEY);
            assert_eq!(w["depth"]["side"].as_str().unwrap(), "front");
            assert_eq!(w["depth"]["depthPacking"].as_u64().unwrap(), 3201);
            if fog && v == 0 {
                println!(
                    "  shape 0 {}: {} triangles, {} vertices",
                    if near { "near" } else { "far" },
                    ix.count() / 3,
                    g.position().count()
                );
            }
        }
    }
    println!("nature-outcrops: {equal} / {total} meshes hash-equal (index, position, normal)");
    for x in &fails {
        println!("  FAIL {x}");
    }
    assert!(fails.is_empty());
}

#[test]
fn the_placement_script_matches_the_js() {
    let gold = Golden::load("models/nature-outcrops.json");
    let case = gold.case("place");
    let tape = case["output"]["tape"].as_array().unwrap();
    let mut oc = Outcrops::new(case["input"]["tier"].as_str().unwrap());
    let mut at = 0usize;
    let (mut asked, mut exact) = (0usize, 0usize);
    let mut tally = (0usize, 0usize);
    let mut fails = Vec::new();
    let mut updates = 0;
    for step in case["steps"].as_array().unwrap() {
        match step["op"].as_str().unwrap() {
            "tier" => oc.set_tier(step["name"].as_str().unwrap()),
            "reset" => oc.reset(),
            "update" => {
                updates += 1;
                let o = &step["out"];
                let t0 = at;
                let mut wrong = None;
                {
                    let mut sample = |x: f64, z: f64| -> Option<OcSample> {
                        let e = tape[at].as_array().unwrap();
                        at += 1;
                        asked += 1;
                        let (wx, wz) = (f(&e[0]), f(&e[1]));
                        if x == wx && z == wz {
                            exact += 1;
                        } else if !(Tol::DEFAULT.ok(x, wx) && Tol::DEFAULT.ok(z, wz)) && wrong.is_none() {
                            wrong = Some(format!("sample {}: asked ({x}, {z}), the JS ({wx}, {wz})", at - 1));
                        }
                        if e.len() == 2 {
                            return None;
                        }
                        Some(OcSample {
                            y: f(&e[2]),
                            sl: f(&e[3]),
                            nx: f(&e[4]),
                            nz: f(&e[5]),
                            rock: f(&e[6]),
                            layer: f(&e[7]),
                            tint: [f(&e[8]), f(&e[9]), f(&e[10])],
                        })
                    };
                    let p = &step["p"];
                    oc.update([f(&p[0]), f(&p[1]), f(&p[2])], f(&step["groundY"]), &mut sample);
                }
                if let Some(w) = wrong {
                    fails.push(format!("update {updates}: {w}"));
                }
                let range = [o["tape"][0].as_u64().unwrap() as usize, o["tape"][1].as_u64().unwrap() as usize];
                if [t0, at] != range {
                    fails.push(format!("update {updates}: asked {:?}, the JS {range:?}", [t0, at]));
                    at = range[1];
                }
                let st = &oc.stats;
                let want = ["cells", "rocks", "near", "tris"].map(|k| o[k].as_u64().unwrap() as usize);
                if [st.cells, st.rocks, st.near, st.tris] != want {
                    fails.push(format!("update {updates}: stats {st:?}, want {want:?}"));
                }
                for (k, w) in o["sets"].as_array().unwrap().iter().enumerate() {
                    let s = &oc.sets[k];
                    if s.n as u64 != w["n"].as_u64().unwrap() || s.visible != w["visible"].as_bool().unwrap() {
                        fails.push(format!("update {updates} set {k}: {} instances, want {}", s.n, w["n"]));
                        continue;
                    }
                    for (name, got) in [("P", &s.p), ("R", &s.r)] {
                        let want = common::b64_f32(w[name].as_str().unwrap());
                        for (i, (g, wv)) in got.iter().zip(&want).enumerate() {
                            tally.0 += 1;
                            if g.to_bits() == wv.to_bits() {
                                tally.1 += 1;
                            } else if !Tol::F32.ok(*g as f64, *wv as f64) {
                                fails.push(format!("update {updates} set {k} a{name}[{i}]: {g} vs {wv}"));
                            }
                        }
                    }
                    if sha256_hex(&f32_le_bytes(&s.c)) != w["C"].as_str().unwrap() {
                        fails.push(format!("update {updates} set {k}: aC differs"));
                    }
                }
                println!("  update {updates}: {:?}", oc.stats);
            }
            o => panic!("op {o}"),
        }
    }
    assert_eq!(at, tape.len());
    println!(
        "nature-outcrops placement: {updates} updates, {asked} sample calls ({exact} at bit-identical (x, z)); aP / aR {} values, {} bit-identical ({:.3} %), the rest within Tol::F32; aC hash-equal",
        tally.0,
        tally.1,
        100.0 * tally.1 as f64 / tally.0.max(1) as f64
    );
    for x in fails.iter().take(40) {
        println!("  FAIL {x}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
}
