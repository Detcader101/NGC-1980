use ngc_core::three::{Euler, Vector3};
use ngc_infantry::{
    bodyvm::BodyOverlay,
    humanfig::HumanFigures,
    rifleman::Rifleman,
    throwvm::ThrowOverlay,
    viewmodel::{SightProfile, ViewLibrary, Viewmodel},
    weapons::ItemAllocator,
};
use serde_json::json;
use std::sync::Arc;

#[test]
fn actual_steady_frames_invalidate_no_topology_across_weapons_and_profiles() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    let (mut r, _) = Rifleman::simple(&json!({"loadout":"range","seed":1980}), &mut ItemAllocator::default());
    let mut frames = 0;
    for profile in [SightProfile::Source, SightProfile::NativeAligned] {
        vm.sight_profile = profile;
        for slot in 0..4 {
            r.state["slot"] = json!(slot);
            vm.update(0.0, &r, &[], &mut library, &mut figures, &mut || 0.5);
            let generation = vm.graph_generation();
            for fps in [60, 150, 360] {
                for i in 0..120 {
                    r.soldier.state["ads"] = json!(i as f64 / 120.0);
                    r.soldier.state["aimYaw"] = json!(i as f64 * 0.003);
                    r.soldier.state["aimPitch"] = json!(i as f64 * 0.002);
                    vm.update(1.0 / fps as f64, &r, &[], &mut library, &mut figures, &mut || 0.5);
                    vm.model.update_matrix_world();
                    vm.rendered();
                    assert_eq!(vm.graph_generation(), generation, "{profile:?}/{slot}/{fps}/{i}");
                    frames += 1;
                }
            }
        }
    }
    println!("{frames} actual steady frames preserve graph generation (all4slots,2profiles,60/150/360fps)");
}

#[test]
fn cached_weapon_reparent_and_real_brass_expiry_and_pool_reuse_invalidate() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    let (r, _) = Rifleman::simple(&json!({"loadout":"range","seed":1980}), &mut ItemAllocator::default());
    vm.update(0.0, &r, &[], &mut library, &mut figures, &mut || 0.5);
    let original = vm.weapon().unwrap().group;
    let before = vm.graph_generation();
    vm.set_weapon("M60", false, &mut figures, &mut || 0.5);
    assert_ne!(vm.graph_generation(), before);
    let objects = vm.model.graph.len();
    let before = vm.graph_generation();
    vm.set_weapon("M16A1", true, &mut figures, &mut || 0.5);
    assert_eq!(vm.weapon().unwrap().group, original);
    assert_eq!(vm.model.graph.len(), objects);
    assert_ne!(vm.graph_generation(), before, "same arena size still reparents a cached gun");
    let before = vm.graph_generation();
    vm.set_weapon("M16A1", true, &mut figures, &mut || 0.5);
    assert_eq!(vm.graph_generation(), before, "actual set_weapon no-op");
    let shot = Arc::new(json!({"e":"wpn","weapon":"M16A1","ev":{"e":"shot","w":"M16A1"}}));
    vm.update(0.0, &r, &[shot], &mut library, &mut figures, &mut || 0.5);
    assert_ne!(vm.graph_generation(), before, "new brass attaches");
    let case = vm.brass[0].mesh;
    let allocated = vm.brass_allocated;
    let before = vm.graph_generation();
    vm.update(0.71, &r, &[], &mut library, &mut figures, &mut || 0.5);
    assert!(vm.brass.is_empty());
    assert_ne!(vm.graph_generation(), before, "expiry detaches");
    let before = vm.graph_generation();
    let shot = Arc::new(json!({"e":"wpn","weapon":"M16A1","ev":{"e":"shot","w":"M16A1"}}));
    vm.update(0.0, &r, &[shot], &mut library, &mut figures, &mut || 0.5);
    assert_ne!(vm.graph_generation(), before, "cached case attaches");
    assert_eq!(vm.brass[0].mesh, case);
    assert_eq!(vm.brass_allocated, allocated);
}

#[test]
fn actual_external_body_throw_overlays_and_graph_operations_are_observed() {
    let mut library = ViewLibrary::default();
    let mut figures = HumanFigures::default();
    let mut vm = Viewmodel::new(&mut library, &mut figures, &mut || 0.5);
    let before = vm.graph_generation();
    let body = BodyOverlay::new_counted(&mut vm.model, vm.arms[1].hand, &mut || 0.5);
    assert_ne!(vm.graph_generation(), before, "real BodyOverlay pad attaches");
    let before = vm.graph_generation();
    let _throw = ThrowOverlay::new_counted_in(&mut vm.model, vm.root, &vm.arms, &mut || 0.5);
    assert_ne!(vm.graph_generation(), before, "real ThrowOverlay meshes attach");
    let before = vm.graph_generation();
    vm.model.graph[body.pad].position = Vector3::new(0.1, 0.2, -0.3);
    vm.model.graph[body.pad].set_rotation(Euler::xyz(0.2, 0.1, 0.4));
    vm.model.graph[body.pad].visible = false;
    vm.model.update_matrix_world();
    assert_eq!(vm.graph_generation(), before, "external pose updates");
    vm.model.graph.attach(vm.root, body.pad);
    assert_ne!(vm.graph_generation(), before, "external attach");
    let before = vm.graph_generation();
    vm.model.graph.remove(vm.root, body.pad);
    assert_ne!(vm.graph_generation(), before, "external remove");
    let before = vm.graph_generation();
    vm.model.graph.remove(vm.root, body.pad);
    vm.model.graph.add(vm.root, vm.root);
    assert_eq!(vm.graph_generation(), before, "no-op calls");
}
