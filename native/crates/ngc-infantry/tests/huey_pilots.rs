#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    crewfig,
    humanfig::{HumanFigures, crew_pose},
};
use serde_json::{Value, json};
#[test]
fn source_huey_pilot_meshes_and_seats() {
    let mut figures = HumanFigures::new();
    let mut tally = geometry::Tally::default();
    let mut pose = Acc::new("crew pose arithmetic and seat matrices", Tol::DEFAULT);
    for c in Golden::load("infantry/huey-pilots.reference.json").cases() {
        let name = c["name"].as_str().unwrap();
        let a = &c["input"]["args"];
        match c["input"]["fn"].as_str().unwrap() {
            "crewGeometry" => {
                let g = figures.helo_pilot(a[2]["seed"].as_u64().unwrap() as usize);
                tally.add(geometry::check_geometry(name, &g, &c["output"], false));
            }
            "crewPose" => {
                let p = crew_pose(a[0].as_str().unwrap(), a[1].as_str(), &a[2]);
                let p0 = Value::Object(p.pose.iter().map(|(n, r)| (n.clone(), json!(r))).collect());
                pose.json(&json!({"pose":p0,"pelvis":p.pelvis,"grip":p.grip}), &c["output"], name);
            }
            "seats" => {
                let mut m = crewfig::huey_pilots(&mut figures);
                m.graph.update_matrix_world(m.root, true);
                let out=m.meshes().iter().map(|(id,_)|json!({"name":m.graph[*id].name,"world":m.graph[*id].matrix_world.elements,"visible":m.graph[*id].visible})).collect::<Vec<_>>();
                pose.json(&json!(out), &c["output"], name);
                assert_eq!(m.materials.len(), 1, "both pilots share source crewMaterial");
            }
            _ => unreachable!(),
        }
    }
    println!("{}", tally.summary("Huey source crew buffers"));
    assert!(pose.report());
}
