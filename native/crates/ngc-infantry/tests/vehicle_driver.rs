#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::vehiclefig;
use serde_json::json;
#[test]
fn source_civilian_vehicle_driver() {
    let mut transforms = Acc::new("civilian driver tree and source materials", Tol::DEFAULT);
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/vehicle-driver.reference.json").cases() {
        let mut calls = 0usize;
        let mut m = vehiclefig::civil_driver(&mut || {
            let r = c["input"]["args"][0][calls].as_f64().unwrap();
            calls += 1;
            r
        });
        assert_eq!(calls, c["output"]["calls"].as_u64().unwrap() as usize);
        m.graph.update_matrix_world(m.root, true);
        let nodes = m.graph.subtree(m.root);
        assert_eq!(nodes.len(), c["output"]["objects"].as_array().unwrap().len());
        for (i, id) in nodes.iter().enumerate() {
            let o = &m.graph[*id];
            let row = &c["output"]["objects"][i];
            transforms.json(&json!({"name":o.name,"parent":o.parent().map(|p|nodes.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"visible":o.visible,"world":o.matrix_world.elements}),&json!({"name":row["name"],"parent":row["parent"],"visible":row["visible"],"world":row["world"]}),"civil tree");
            if let Some(p) = m.scene.meshes.get(id) {
                tally.add(geometry::check_geometry(c["name"].as_str().unwrap(), &p.geometry, &row["geometry"], false));
                let mat = m.material(&p.material).unwrap();
                assert_eq!(mat.kind, ngc_geo::MaterialKind::Lambert);
                transforms.json(&json!({"type":"MeshLambertMaterial","color":[mat.color.r,mat.color.g,mat.color.b],"flatShading":mat.flat_shading,"vertexColors":mat.vertex_colors}),&row["material"],"civil material");
            }
        }
    }
    println!("{}", tally.summary("civilian vehicle driver geometry"));
    assert!(transforms.report());
}
