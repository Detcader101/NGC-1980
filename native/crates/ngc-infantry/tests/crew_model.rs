#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::{crewfig::CrewFigures, humanfig::HumanFigures};
use serde_json::json;
#[test]
fn source_crew_geometry_and_single_multi_figure_models() {
    let mut crew = CrewFigures::default();
    let mut figures = HumanFigures::new();
    let mut tally = geometry::Tally::default();
    let mut data = Acc::new("crew source Model hierarchy and LOD", Tol::DEFAULT);
    let mut models = vec![];
    for c in Golden::load("infantry/crew-model.reference.json").cases() {
        let a = &c["input"]["args"];
        let name = c["name"].as_str().unwrap();
        if c["input"]["fn"] == "geometry" {
            let g = crew.geometry(a[0].as_str().unwrap(), a[1].as_str().unwrap(), &a[2], &mut figures);
            tally.add(geometry::check_geometry(name, &g, &c["output"], false));
        } else {
            if c["input"]["fn"] == "mesh" {
                models.push(crew.mesh(a[0].as_array().unwrap(), None, &mut figures));
            }
            let index = if c["input"]["fn"] == "refresh" { a[0].as_u64().unwrap() as usize } else { models.len() - 1 };
            let result = &mut models[index];
            result.refresh_shared(&crew);
            result.set_render_order(a[1].as_f64().unwrap());
            let m = &mut result.model;
            m.update_matrix_world();
            let list = m.graph.subtree(m.root);
            let mut objects = vec![];
            let mut want = c["output"].clone();
            for (i, id) in list.iter().enumerate() {
                let o = &m.graph[*id];
                let mesh = m.scene.meshes.get(id);
                let kind = if m.lods.iter().any(|(obj, _)| obj == id) {
                    "lod"
                } else if mesh.is_some() {
                    "mesh"
                } else {
                    "group"
                };
                let mut row = json!({"name":o.name,"parent":o.parent().map(|p|list.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"kind":kind,"visible":o.visible,"world":o.matrix_world.elements,"renderOrder":mesh.map_or(result.render_order,|p|p.render_order)});
                if let Some(mesh) = mesh {
                    let geo = want["objects"][i].as_object_mut().unwrap().remove("geometry").unwrap();
                    tally.add(geometry::check_geometry(name, &mesh.geometry, &geo, false));
                    let mat = m.material(&mesh.material).unwrap();
                    row["material"] = json!({"name":mat.name,"roughness":mat.roughness,"metalness":mat.metalness,"patch":"lp-person-v2"});
                }
                objects.push(row);
            }
            let levels = m
                .lods
                .first()
                .map(|(_, l)| {
                    l.iter()
                        .map(|(id, d)| json!([list.iter().position(|obj| obj == id).unwrap(), d]))
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            let got = json!({"objects":objects,"levels":levels});
            data.json(&got, &want, name);
        }
    }
    println!("{}", tally.summary("source crew figure buffers"));
    assert!(data.report());
}
