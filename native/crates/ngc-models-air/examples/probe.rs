use ngc_models_air::*;
fn main() {
    let h = hueyhifi::build_huey_hifi(&hueymodel::HUEY);
    for (id, part) in h.model.meshes() {
        let n = &h.model.graph[id].name;
        if n == "fuselage" || n == "cabinLining" || n == "doghouse" {
            for k in h.model.mesh_materials(id) {
                let m = h.model.material(k).unwrap();
                println!(
                    "{n}: key {k} map {:?} alpha_map {:?} alpha_test {} transparent {} side {:?} bump {:?} rough {:?} role {:?}",
                    m.map, m.alpha_map, m.alpha_test, m.transparent, m.side, m.bump_map, m.roughness_map, m.role
                );
            }
            println!(
                "  parent {:?} pos {:?}",
                h.model.graph[h.model.graph[id].parent().unwrap()].name,
                h.model.graph[id].position
            );
            let _ = part;
        }
    }
}
