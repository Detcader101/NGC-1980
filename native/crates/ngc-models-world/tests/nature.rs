//! renderkit/nature.js, what is built once, against the JS (native/golden/models/nature-geo.json, exporter
//! tools/golden/models/nature-geo.mjs): the tiers and constants, the shared uniforms per tier, every species' detail /
//! mid / lite mesh and the four clutter meshes (every attribute hash-equal), the materials and depth materials.

mod common;

use ngc_geo::Side;
use ngc_golden::{Golden, Tol, Value};
use ngc_models_world::nature::{
    self, CONE_MARGIN, CONE_TURN, LEAF_TILES, Level, MatKind, NATURE_TIERS, NatureShared, cl, clutter_geos,
    depth_material, grass_material, nature_material, tree_geo,
};

fn side_name(s: Side) -> &'static str {
    match s {
        Side::Front => "front",
        Side::Back => "back",
        Side::Double => "double",
    }
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn data_matches_the_js() {
    let gold = Golden::load("models/nature-geo.json");
    let out = &gold.case("data")["output"];
    let order: Vec<&str> = out["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(order, NATURE_TIERS.iter().map(|t| t.name).collect::<Vec<_>>());
    for t in NATURE_TIERS {
        let w = &out["tiers"][t.name];
        let wt = &w["tier"];
        for (k, v) in [
            ("detailR", t.detail_r),
            ("band", t.band),
            ("clutterR", t.clutter_r),
            ("grass", t.grass),
            ("rocks", t.rocks),
            ("bush", t.bush),
            ("micro", t.micro),
            ("microR", t.micro_r),
        ] {
            assert_eq!(v, f(&wt[k]), "{} {k}", t.name);
        }
        assert_eq!(t.lite_mid, wt["liteMid"].as_bool().unwrap_or(false), "{} liteMid", t.name);
        let s = NatureShared::new(t.name);
        for (k, v) in s.u_nat_lod.iter().enumerate() {
            assert_eq!(*v, f(&w["uNatLod"][k]), "{} uNatLod", t.name);
        }
        assert_eq!(s.u_clut_r, f(&w["uClutR"]));
        assert_eq!(s.u_wind, f(&w["uWind"]));
        for k in 0..3 {
            assert!(Tol::EXACT.ok(s.u_nat_sun[k], f(&w["uNatSun"][k])), "{} uNatSun", t.name);
            assert_eq!(s.u_nat_sun_col[k], f(&w["uNatSunCol"][k]));
        }
    }
    let c = &out["CL"];
    for (k, v) in [
        ("GRASS", cl::GRASS),
        ("SAND", cl::SAND),
        ("ROCK", cl::ROCK),
        ("SHINGLE", cl::SHINGLE),
        ("MUD", cl::MUD),
        ("DIRT", cl::DIRT),
        ("DUNE", cl::DUNE),
    ] {
        assert_eq!(v as f64, f(&c[k]), "CL.{k}");
    }
    assert_eq!(LEAF_TILES, f(&out["LEAF_TILES"]));
    assert_eq!(CONE_MARGIN, f(&out["CONE_MARGIN"]));
    assert_eq!(CONE_TURN, f(&out["CONE_TURN"]));
    assert_eq!(ngc_world::visibility::lod::NEAR, f(&out["LOD"]["near"]));
    assert_eq!(ngc_world::visibility::lod::BLEND, f(&out["LOD"]["blend"]));
    assert!(out["TERRAIN_ON"].as_bool().unwrap(), "the grass colour patch assumes the RenderKit terrain on");
    assert_eq!(nature::nature_tier_name(Some(" MED "), Some("low")), "med");
    assert_eq!(nature::nature_tier_name(None, Some("ultra")), "high");
    assert_eq!(nature::nature_tier_name(None, None), "high");
}

fn check_mat(label: &str, m: &ngc_geo::Material, w: &Value) {
    assert_eq!(w["type"].as_str().unwrap(), "MeshLambertMaterial", "{label}");
    assert_eq!(m.kind, ngc_geo::MaterialKind::Lambert);
    assert_eq!(side_name(m.side), w["side"].as_str().unwrap(), "{label} side");
    assert_eq!(m.vertex_colors, w["vertexColors"].as_bool().unwrap());
    assert!(w["alphaToCoverage"].as_bool().unwrap());
    assert!(m.extra.iter().any(|(k, v)| k == "alphaToCoverage" && v == "true"));
    assert!(!w["transparent"].as_bool().unwrap() && !m.transparent);
    assert_eq!(m.patches[0], w["key"].as_str().unwrap(), "{label} key");
    let gain = m.extra.iter().find(|(k, _)| k == "gain").map(|(_, v)| v.parse::<f64>().unwrap());
    assert_eq!(gain, Some(f(&w["gain"])), "{label} gain");
}

fn check_depth(label: &str, d: &nature::DepthMaterial, w: &Value) {
    assert_eq!(w["type"].as_str().unwrap(), "MeshDepthMaterial");
    assert_eq!(side_name(d.side), w["side"].as_str().unwrap(), "{label} depth side");
    assert_eq!(d.rgba_packing, w["depthPacking"].as_u64().unwrap() == 3201, "{label} RGBADepthPacking");
    assert_eq!(d.key, w["key"].as_str().unwrap(), "{label} depth key");
}

#[test]
fn every_mesh_matches_the_js() {
    let gold = Golden::load("models/nature-geo.json");
    let kinds = ["fir", "pine", "broad", "scrub"];
    let mut equal = 0;
    let mut total = 0;
    let mut fails = Vec::new();
    let mut sizes = Vec::new();
    for fog in [true, false] {
        let tag = if fog { "fog" } else { "plain" };
        let out = &gold.case(&format!("forest/{tag}"))["output"];
        assert_eq!(out["root"].as_str().unwrap(), "rk-nature-forest");
        assert_eq!(out["children"].as_u64().unwrap(), 16);
        for (lvl, level, mk) in [
            ("detail", Level::Detail, MatKind::Detail),
            ("mid", Level::Mid, MatKind::Mid),
            ("lite", Level::Lite, MatKind::Mid),
            ("far", Level::Lite, MatKind::Far),
        ] {
            let side = if lvl == "detail" || lvl == "mid" { Side::Double } else { Side::Front };
            let mat = nature_material(mk, fog, side, 1.4);
            for (k, kn) in kinds.iter().enumerate() {
                let w = &out["sets"][lvl][k];
                let b = tree_geo(k as u8, level);
                let g = b.geometry();
                let d = common::buffer_geo_diff(&format!("{tag}/{lvl}/{kn}"), &g, &w["geo"]);
                total += 1;
                if d.is_empty() {
                    equal += 1;
                } else {
                    fails.extend(d);
                }
                assert_eq!(b.tris() as u64, w["tris"].as_u64().unwrap(), "{lvl}/{kn} tris");
                assert_eq!(w["cap"].as_u64().unwrap(), if lvl == "detail" { 2500 } else { 4000 });
                assert_eq!(w["rkShadow"].as_str().unwrap(), if lvl == "far" { "receive" } else { "both" });
                assert!(!w["castShadow"].as_bool().unwrap() && w["receiveShadow"].as_bool().unwrap());
                assert!(!w["frustumCulled"].as_bool().unwrap() && !w["matrixAutoUpdate"].as_bool().unwrap());
                check_mat(&format!("{lvl}/{kn}"), &mat, &w["material"]);
                check_depth(lvl, &depth_material(mk), &w["depth"]);
                if fog {
                    sizes.push(format!("{lvl}/{kn}: {} tris, {} vertices", b.tris(), b.p.len() / 3));
                }
            }
        }
        let out = &gold.case(&format!("clutter/{tag}"))["output"];
        assert_eq!(out["root"].as_str().unwrap(), "rk-nature-clutter");
        assert!(out["sharedRockStone"].as_bool().unwrap());
        let geos = clutter_geos();
        for (i, t) in ["tuft", "bush", "rock", "stone"].iter().enumerate() {
            let w = &out["sets"][*t];
            let g = geos[i].geometry();
            let d = common::buffer_geo_diff(&format!("{tag}/{t}"), &g, &w["geo"]);
            total += 1;
            if d.is_empty() {
                equal += 1;
            } else {
                fails.extend(d);
            }
            assert_eq!(geos[i].tris() as u64, w["tris"].as_u64().unwrap(), "{t} tris");
            assert_eq!(w["cap"].as_u64().unwrap(), if *t == "tuft" { 20000 } else { 3000 });
            assert_eq!(w["rkShadow"].as_str().unwrap(), if *t == "rock" || *t == "bush" { "both" } else { "receive" });
            let mat = match *t {
                "tuft" => grass_material(fog),
                "bush" => nature_material(MatKind::Clutter, fog, Side::Double, 1.4),
                _ => nature_material(MatKind::Clutter, fog, Side::Front, 1.5),
            };
            check_mat(t, &mat, &w["material"]);
            check_depth(t, &depth_material(MatKind::Clutter), &w["depth"]);
            if fog {
                sizes.push(format!("clutter {t}: {} tris", geos[i].tris()));
            }
        }
    }
    println!("nature-geo: {equal} / {total} meshes hash-equal (7 attributes each)");
    for s in sizes {
        println!("  {s}");
    }
    for f in &fails {
        println!("  FAIL {f}");
    }
    assert!(fails.is_empty());
}

#[test]
fn the_leaf_atlas_matches_the_js() {
    use ngc_core::rng::Mulberry32;
    use ngc_golden::{Acc, sha256_hex};
    let gold = Golden::load("models/nature-atlas.json");
    let out = &gold.case("atlas")["output"];
    let a = nature::LEAF_ATLAS;
    let mut c = ngc_canvas::Ctx2d::new(a.width, a.height);
    nature::draw_leaf_atlas(&mut c);
    let mut acc = Acc::new("nature-atlas", Tol::DEFAULT);
    acc.json(&c.into_tape().to_json(), &out["tape"], "atlas");
    assert!(acc.report());
    let t = &out["texture"];
    assert_eq!(t["name"].as_str().unwrap(), a.name);
    assert_eq!((t["width"].as_u64().unwrap(), t["height"].as_u64().unwrap()), (a.width as u64, a.height as u64));
    assert_eq!(t["anisotropy"].as_u64().unwrap(), a.anisotropy as u64);
    assert!(t["generateMipmaps"].as_bool().unwrap());
    assert_eq!(t["minFilter"].as_u64().unwrap(), 1008, "LinearMipmapLinearFilter");
    assert_eq!(t["magFilter"].as_u64().unwrap(), 1006, "LinearFilter");
    assert_eq!(t["colorSpace"].as_str().unwrap(), "", "NoColorSpace");
    // the pass over the read-back pixels, on the exporter's seeded bytes
    let mut r = Mulberry32::new(gold.doc["seed"].as_u64().unwrap() as u32);
    let mut d: Vec<u8> = (0..a.width * a.height * 4).map(|_| (r.next_f64() * 256.0).floor() as u8).collect();
    nature::leaf_atlas_finish(&mut d);
    let zeroed = d.as_chunks::<4>().0.iter().filter(|p| p[3] == 0).count();
    assert_eq!(zeroed as u64, t["zeroed"].as_u64().unwrap());
    assert_eq!(sha256_hex(&d), t["sha"].as_str().unwrap());
}

#[test]
fn the_models_hold_the_meshes_in_the_js_order() {
    use ngc_models_world::nature::{clutter_model, forest_model};
    use ngc_models_world::outcrops::outcrops_model;
    let (f, ids) = forest_model(true);
    assert_eq!(f.graph[f.root].name, "rk-nature-forest");
    assert_eq!(f.meshes().len(), 16);
    assert_eq!(f.materials.len(), 4, "one material per level");
    assert_eq!(f.meshes()[0].0, ids[0][0]);
    assert_eq!(f.mesh_materials(ids[3][2]), vec!["nature-far"]);
    let (c, cids) = clutter_model(false);
    assert_eq!(c.graph[c.root].name, "rk-nature-clutter");
    assert_eq!(c.meshes().len(), 4);
    assert_eq!(c.mesh_materials(cids[2]), c.mesh_materials(cids[3]), "rock and stone share a material");
    let (o, oids) = outcrops_model(true);
    assert_eq!(o.graph[o.root].name, "rk-terrain-outcrops");
    assert_eq!(o.meshes().len(), 8);
    assert_eq!(o.mesh_materials(oids[0]), vec!["outcrop-near"]);
    assert_eq!(o.mesh_materials(oids[7]), vec!["outcrop-far"]);
    assert_eq!(o.material("outcrop-near").unwrap().patches[0], "rkoutcrop-nF");
}
