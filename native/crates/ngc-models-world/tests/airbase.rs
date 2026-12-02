//! world/airbasemesh.js buildAirbase against the JS (native/golden/models/world-airbase.json, exporter
//! tools/golden/models/world-airbase.mjs): the six scene objects in order, every geometry attribute hash-equal, the
//! bounding spheres, the materials (class, flags, polygon offset, the shader patches by program key), the lamps'
//! instance matrices and colours (Float32 bytes) and the light count.

mod common;

use ngc_geo::{MaterialKind, Side};
use ngc_golden::{Golden, Tol, sha256_hex};
use ngc_models_world::airbasemesh::build_airbase;
use ngc_world::airbase::airbase;

fn f32_bytes(a: &[f64]) -> Vec<u8> {
    a.iter().flat_map(|&v| (v as f32).to_le_bytes()).collect()
}

#[test]
fn airbase_matches_the_js() {
    let gold = Golden::load("models/world-airbase.json");
    let t0 = std::time::Instant::now();
    let ab = build_airbase(airbase());
    let model = ab.to_model();
    let ms = std::time::Instant::now() - t0;
    let meshes = model.meshes();
    let mut fails: Vec<String> = Vec::new();
    let mut geos = 0;
    for case in gold.cases() {
        let name = case["name"].as_str().unwrap();
        let out = &case["output"];
        if name == "summary" {
            assert_eq!(meshes.len() as u64, out["objects"].as_u64().unwrap(), "objects");
            assert_eq!(ab.lights.len() as u64, out["lightCount"].as_u64().unwrap(), "lights");
            continue;
        }
        let k = case["input"]["index"].as_u64().unwrap() as usize;
        let (id, part) = meshes[k];
        assert_eq!(model.graph[id].name, out["name"].as_str().unwrap(), "{name}");
        assert!(
            !model.graph[id].matrix_auto_update || out["matrixAutoUpdate"].as_bool().unwrap(),
            "{name}: matrixAutoUpdate"
        );
        fails.extend(common::buffer_geo_diff(name, &part.geometry, &out["geo"]));
        geos += 1;
        let s = part.geometry.bounding_sphere.unwrap();
        let w = out["sphere"].as_array().unwrap();
        for (j, v) in [s.center.x, s.center.y, s.center.z, s.radius].into_iter().enumerate() {
            if !Tol::DEFAULT.ok(v, w[j].as_f64().unwrap()) {
                fails.push(format!("{name}: sphere {j} {v} vs {}", w[j]));
            }
        }
        let mat = model.material(&part.material).unwrap();
        let wm = &out["material"];
        let kind = match mat.kind {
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
        let want_patches: Vec<&str> = key.split('|').collect();
        // the program key: its first token is the material's own key (a plain Lambert's default key is its onBeforeCompile
        // source: "lambert" here), the |-tokens after it are patches chained on (rklod: renderkit/lod.js detail)
        let got_ok = want_patches.iter().enumerate().all(|(j, p)| {
            if j == 0 {
                if p.starts_with("onBeforeCompile") { mat.patches[0] == "lambert" } else { mat.patches[0] == *p }
            } else {
                mat.patches.iter().any(|q| q == p)
            }
        });
        let po = wm["polygonOffset"].as_array().map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()));
        let col = wm["color"].as_array().unwrap();
        let ok = kind == wm["type"].as_str().unwrap()
            && side == wm["side"].as_str().unwrap()
            && mat.vertex_colors == wm["vertexColors"].as_bool().unwrap()
            && mat.transparent == wm["transparent"].as_bool().unwrap()
            && mat.opacity == wm["opacity"].as_f64().unwrap()
            && mat.depth_write == wm["depthWrite"].as_bool().unwrap()
            && mat.tone_mapped == wm["toneMapped"].as_bool().unwrap()
            && mat.polygon_offset == po
            && got_ok
            && [mat.color.r, mat.color.g, mat.color.b]
                .iter()
                .zip(col)
                .all(|(a, b)| Tol::DEFAULT.ok(*a, b.as_f64().unwrap()));
        if !ok {
            fails.push(format!("{name}: material {mat:?} vs {wm}"));
        }
        if let Some(cnt) = out["count"].as_u64() {
            let (_, mats) = model.instances.iter().find(|(o, _)| *o == id).unwrap();
            let (_, cols) = model.instance_colors.iter().find(|(o, _)| *o == id).unwrap();
            assert_eq!(mats.len() as u64, cnt, "{name}: instances");
            let mb: Vec<f64> = mats.iter().flat_map(|m4| m4.elements).collect();
            let cb: Vec<f64> = cols.iter().flat_map(|c| [c.r, c.g, c.b]).collect();
            if sha256_hex(&f32_bytes(&mb)) != out["instanceMatrix"]["sha"].as_str().unwrap() {
                fails.push(format!("{name}: instance matrices differ"));
            }
            if sha256_hex(&f32_bytes(&cb)) != out["instanceColor"]["sha"].as_str().unwrap() {
                fails.push(format!("{name}: instance colours differ"));
            }
        }
    }
    let tris: usize = [&ab.pavement, &ab.markings, &ab.buildings, &ab.fixtures, &ab.fence].iter().map(|b| b.tris).sum();
    println!(
        "world-airbase: {geos} objects, every geometry attribute hash-equal; {} lamps; pavement {} markings {} buildings {} fixtures {} fence {} triangles ({tris} in all) + 790 instanced spheres of 48; {} materials; built in {:.0} ms",
        ab.lights.len(),
        ab.pavement.tris,
        ab.markings.tris,
        ab.buildings.tris,
        ab.fixtures.tris,
        ab.fence.tris,
        model.materials.len(),
        ms.as_secs_f64() * 1000.0
    );
    for f in &fails {
        println!("  FAIL {f}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
}
