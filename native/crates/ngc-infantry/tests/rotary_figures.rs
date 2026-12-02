#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{
    figures::{Figure, FigureLibrary},
    humanfig::HumanFigures,
};
use serde_json::{Value, json};
fn snapshot(f: &mut Figure) -> Value {
    f.model.update_matrix_world();
    let m = &f.model;
    let list = m.graph.subtree(m.root);
    let objects=list.iter().map(|id|{let o=&m.graph[*id];let mut row=json!({"name":o.name,"parent":o.parent().map(|p|list.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"visible":o.visible,"world":o.matrix_world.elements});if let Some(mesh)=m.scene.meshes.get(id){let mat=m.material(&mesh.material).unwrap();let standard=mat.kind==ngc_geo::MaterialKind::Standard;row["material"]=json!({"name":mat.name,"type":if standard{"MeshStandardMaterial"}else{"MeshBasicMaterial"},"vertexColors":mat.vertex_colors});if standard{row["material"]["roughness"]=json!(mat.roughness);row["material"]["metalness"]=json!(mat.metalness);}
if let Some(s)=m.skins.iter().find(|s|s.mesh==*id){row["bindInverse"]=json!(s.bind_matrix_inverse.elements);row["bones"]=json!(s.bones.iter().map(|b|list.iter().position(|id|id==b).unwrap()).collect::<Vec<_>>());row["blink"]=json!(m.morph_targets.iter().find(|(obj,_)|obj==id).map(|(_,t)|t.influences.clone()).unwrap_or_default());}}row}).collect::<Vec<_>>();
    json!({"objects":objects})
}
#[test]
fn source_rotary_parts_and_lazy_seated_rig() {
    let mut library = FigureLibrary::default();
    let mut figures = HumanFigures::new();
    let mut current = None;
    let mut tally = geometry::Tally::default();
    let mut data = Acc::new("rotary source trees and animated matrices", Tol::DEFAULT);
    for c in Golden::load("infantry/rotary-figures.reference.json").cases() {
        let a = &c["input"]["args"];
        let name = c["name"].as_str().unwrap();
        if c["input"]["fn"] == "build" {
            current = Some(if a[0] == "marine" {
                library.build_marine(
                    a[1]["variant"].as_u64().unwrap() as usize,
                    a[1]["scale"].as_f64().unwrap(),
                    &mut figures,
                )
            } else {
                library.build_machine(a[1]["scale"].as_f64().unwrap())
            });
        } else {
            current.as_mut().unwrap().pose(a[2].as_str().unwrap(), a[3].as_f64().unwrap(), &mut figures);
        }
        let f = current.as_mut().unwrap();
        let got = snapshot(f);
        let mut want = c["output"].clone();
        let list = f.model.graph.subtree(f.model.root);
        for (i, id) in list.iter().enumerate() {
            if let Some(geo) = want["objects"][i].as_object_mut().unwrap().remove("geometry") {
                tally.add(geometry::check_geometry(name, &f.model.scene.meshes[id].geometry, &geo, false));
            }
        }
        data.json(&got, &want, name);
    }
    println!("{}", tally.summary("rotary source figure buffers"));
    assert!(data.report());
}
