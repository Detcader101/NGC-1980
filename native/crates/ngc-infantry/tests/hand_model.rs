#[path = "../../ngc-geo/tests/common/mod.rs"]
mod geometry;
use ngc_golden::{Acc, Golden, Tol};
use ngc_infantry::handrig;
use serde_json::json;
#[test]
fn source_articulated_hand_model_buffers_bindings_and_material() {
    let mut data = Acc::new("articulated hand Model/bind/material", Tol::EXACT);
    let mut tally = geometry::Tally::default();
    for c in Golden::load("infantry/hand-model.reference.json").cases() {
        let mut h = handrig::build_hand(c["input"]["args"][0].as_str().unwrap());
        h.update_matrix_world();
        tally.add(geometry::check_geometry(
            c["name"].as_str().unwrap(),
            &h.model.scene.meshes[&h.mesh].geometry,
            &c["output"]["geometry"],
            false,
        ));
        let list = h.model.graph.subtree(h.model.root);
        let objects=list.iter().map(|id|{let o=&h.model.graph[*id];json!({"name":o.name,"parent":o.parent().map(|p|list.iter().position(|id|*id==p).unwrap()as i32).unwrap_or(-1),"visible":o.visible,"world":o.matrix_world.elements})}).collect::<Vec<_>>();
        let mat = h.model.material(&h.model.scene.meshes[&h.mesh].material).unwrap();
        let skin = &h.model.skins[0];
        let got = json!({"objects":objects,"material":{"type":"MeshPhongMaterial","vertexColors":mat.vertex_colors,"shininess":mat.shininess,"specular":[mat.specular.r,mat.specular.g,mat.specular.b],"side":if mat.side==ngc_geo::Side::Double{2}else{0}},"skin":{"mesh":list.iter().position(|id|*id==h.mesh).unwrap(),"bones":skin.bones.iter().map(|id|list.iter().position(|obj|*obj==*id).unwrap()).collect::<Vec<_>>(),"inverse":skin.inverse_bind_matrices.iter().map(|m|m.elements).collect::<Vec<_>>(),"bind":skin.bind_matrix.elements,"bindInverse":skin.bind_matrix_inverse.elements},"wrist":[h.wrist.x,h.wrist.y,h.wrist.z]});
        let mut want = c["output"].clone();
        want.as_object_mut().unwrap().remove("geometry");
        data.json(&got, &want, c["name"].as_str().unwrap());
    }
    println!("{}", tally.summary("articulated hand source buffers"));
    assert!(data.report());
}
