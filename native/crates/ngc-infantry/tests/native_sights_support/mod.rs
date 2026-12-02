use ngc_core::three::Vector3;
use ngc_infantry::viewmodel::Viewmodel;

/// Read the live model's independently chosen aperture/reticle centres and blade surface.
/// No calls to SightLine or the placement implementation.
pub fn measure(vm: &mut Viewmodel, gl: bool) -> [Vector3; 2] {
    vm.model.update_matrix_world();
    let w = &vm.weapons[vm.active.unwrap()].1;
    let g = w.group;
    let (rear, part, lo_z, hi_z, lo_y, max_x) = match w.key.as_str() {
        "M16A1" if gl => {
            let q = w.part("quadArm").unwrap();
            (vm.model.graph.local_to_world(q, Vector3::new(0.0, 0.006, 0.006)), q, -0.068, -0.064, 0.009, 0.0016)
        }
        "M16A1" => (
            vm.model.graph.local_to_world(w.part("aperture").unwrap(), Vector3::new(0.0, 0.006, 0.0)),
            g,
            -0.5013,
            -0.4987,
            -0.014,
            0.001,
        ),
        "M60" => {
            let leaf = w.part("leaf").unwrap();
            let slide = vm.model.graph.subtree(leaf).into_iter().find(|i| vm.model.graph[*i].name == "slide").unwrap();
            (
                vm.model.graph.local_to_world(slide, Vector3::new(0.0, 0.002, 0.0)),
                w.part("barrel").unwrap(),
                -0.554,
                -0.548,
                0.06,
                0.0013,
            )
        }
        "M72A2" => {
            return [
                vm.model.graph.local_to_world(w.part("rearSight").unwrap(), Vector3::new(0.0, 0.027, 0.0)),
                vm.model.graph.get_world_position(w.part("reticle").unwrap()),
            ];
        }
        "M1911A1" => {
            let slide = w.part("slide").unwrap();
            (vm.model.graph.local_to_world(slide, Vector3::new(0.0, 0.0, 0.003)), slide, -0.179, -0.168, -0.006, 0.0012)
        }
        _ => panic!("unsupported measurement"),
    };
    let mut points = vec![];
    for id in vm.model.graph.subtree(part) {
        let Some(mesh) = vm.model.scene.meshes.get(&id) else { continue };
        let p = mesh.geometry.position();
        for i in 0..p.count() {
            let a = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
            let a = vm.model.graph.local_to_world(id, a);
            let a = vm.model.graph.world_to_local(part, a);
            if a.x.abs() < max_x && a.z > lo_z && a.z < hi_z && a.y > lo_y {
                points.push(a);
            }
        }
    }
    assert!(!points.is_empty(), "missing real blade surface {}", w.key);
    let top = points.iter().map(|v| v.y).fold(f64::NEG_INFINITY, f64::max);
    points.retain(|v| (v.y - top).abs() < 1e-9);
    // Symmetric blade face: midpoint of the actual sampled top surface.
    let min_z = points.iter().map(|v| v.z).fold(f64::INFINITY, f64::min);
    let max_z = points.iter().map(|v| v.z).fold(f64::NEG_INFINITY, f64::max);
    let front = vm.model.graph.local_to_world(part, Vector3::new(0.0, top, (min_z + max_z) / 2.0));
    [rear, front]
}
