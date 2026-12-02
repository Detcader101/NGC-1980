//! world/gfx.js against the JS (native/golden/models/world-gfx.json, exporter tools/golden/models/world-gfx.mjs):
//! the world and ground materials life.js makes (class, vertex colours, side, polygon offset, the program cache key
//! that names the shader patches) and geoFrom (attributes, types, hashes, bounding sphere).

mod common;

use ngc_geo::Side;
use ngc_geo::worldkit::{Geo, SURF, col, surf};
use ngc_golden::{Golden, Tol};
use ngc_models_world::gfx::{Lod, WorldMat, geo_from, ground_material, world_material};

#[test]
fn materials_and_geo_from_match_the_js() {
    let gold = Golden::load("models/world-gfx.json");
    let mut n = 0;
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        let out = &case["output"];
        if name == "geoFrom" {
            let mut g = Geo::new();
            g.weather(0.0, 1.0, 0.3, 0.07).push(3.0, 0.5, -2.0, 0.4, 0.0, 0.0, 1.0);
            g.box_(0.0, 0.0, 0.0, 4.0, 3.0, 5.0, col(0xe9e5da, 1.0), 1, None);
            g.gable(0.0, 3.0, 0.0, 4.0, 5.0, 2.0, col(0x4b515b, 1.0), Some(col(0xe9e5da, 1.0)), 0.35);
            g.pop().unweather();
            g.strut([0.0, 0.0, 0.0], [1.0, 6.0, 2.0], 0.2, surf(col(0x7c8186, 1.0), SURF::METAL));
            let geo = geo_from(&g.build());
            let d = common::buffer_geo_diff(name, &geo, &out["geo"]);
            assert!(d.is_empty(), "{d:?}");
            let s = geo.bounding_sphere.unwrap();
            let w = out["sphere"].as_array().unwrap();
            for (k, v) in [s.center.x, s.center.y, s.center.z, s.radius].into_iter().enumerate() {
                assert!(Tol::EXACT.ok(v, w[k].as_f64().unwrap()), "{name}: sphere {k}: {v} vs {}", w[k]);
            }
            n += 1;
            continue;
        }
        let fog = case["input"]["fog"].as_bool().unwrap_or(false);
        let lod = |l| Some(l);
        let m = match name.rsplit('/').next().unwrap() {
            "sN" => world_material(&WorldMat { fog, lod: lod(Lod::Near), ..WorldMat::default() }),
            "sF" => world_material(&WorldMat { fog, lod: lod(Lod::Far), ..WorldMat::default() }),
            "gN" => ground_material(fog, false, lod(Lod::Near)),
            "gF" => ground_material(fog, true, lod(Lod::Far)),
            "sD" => world_material(&WorldMat { fog, lod: lod(Lod::Detail), ..WorldMat::default() }),
            "ruins" => world_material(&WorldMat { fog, lod: lod(Lod::All), ..WorldMat::default() }),
            "plain" => world_material(&WorldMat::default()),
            "double" => world_material(&WorldMat { side: Side::Double, ..WorldMat::default() }),
            "nodetail" => world_material(&WorldMat { detail: None, ..WorldMat::default() }),
            "class5" => world_material(&WorldMat { detail: Some(5), ..WorldMat::default() }),
            "ground" => ground_material(false, false, None),
            o => panic!("case {o}"),
        };
        assert_eq!(out["type"].as_str().unwrap(), "MeshLambertMaterial", "{name}");
        assert_eq!(m.kind, ngc_geo::MaterialKind::Lambert);
        assert_eq!(m.vertex_colors, out["vertexColors"].as_bool().unwrap(), "{name}");
        let side = match m.side {
            Side::Front => "front",
            Side::Back => "back",
            Side::Double => "double",
        };
        assert_eq!(side, out["side"].as_str().unwrap(), "{name}");
        let po = out["polygonOffset"].as_array().map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()));
        assert_eq!(m.polygon_offset, po, "{name}");
        assert_eq!(m.patches[0], out["key"].as_str().unwrap(), "{name}");
        assert_eq!((m.opacity, m.transparent), (1.0, false));
        n += 1;
    }
    println!(
        "world-gfx: {n} cases equal (17 materials by class, side, offset and program key; geoFrom's buffers hash-equal, sphere exact)"
    );
}
