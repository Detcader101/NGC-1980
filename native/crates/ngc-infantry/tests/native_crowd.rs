use ngc_core::three::{Euler, Vector3};
use ngc_infantry::{
    figures::{EquipmentProfile, FigureLibrary},
    humanfig::HumanFigures,
};

#[test]
fn fixed_rifle_and_built_support_hand_survive_stature_and_every_lite_pose() {
    let mut lib = FigureLibrary::default();
    let mut human = HumanFigures::default();
    let mut rows = 0;
    let mut worst_contact = 0.0f64;
    let mut worst_surface = 0.0f64;
    for variant in 0..4 {
        for scale in [0.90, 0.95, 1.0, 1.05, 1.10] {
            let mut f =
                lib.build_marine_with_equipment(variant, scale, &mut human, EquipmentProfile::NativeFixedM16).unwrap();
            let root = f.model.root;
            f.model.graph[root].position = Vector3::new(17.0, 3.0, -25.0);
            f.model.graph[root].set_rotation(Euler::xyz(0.0, 1.3, 0.0));
            for state in ["stand", "walk", "run", "kneel", "aim", "prone", "dead"] {
                f.pose_lite(state, 0.7);
                f.model.update_matrix_world();
                let e = f.equipment.as_ref().unwrap();
                let gun = e.weapon.group;
                let inverse = f.model.graph[gun].matrix_world.invert();
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for id in f.model.graph.subtree(gun) {
                    if let Some(m) = f.model.scene.meshes.get(&id) {
                        let p = m.geometry.position();
                        for i in 0..p.count() {
                            let v = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i))
                                .apply_matrix4(&f.model.graph[id].matrix_world)
                                .apply_matrix4(&inverse);
                            lo = lo.min(v.z);
                            hi = hi.max(v.z);
                        }
                    }
                }
                // Read the actual transformed rifle, along its own unit longitudinal world axis.
                let axis = Vector3::new(0.0, 0.0, 1.0).apply_quaternion(f.model.graph.get_world_quaternion(gun));
                let p0 = f.model.graph.local_to_world(gun, Vector3::new(0.0, 0.0, lo));
                let p1 = f.model.graph.local_to_world(gun, Vector3::new(0.0, 0.0, hi));
                assert!(
                    (p1.sub(p0).dot(axis) - 0.9995).abs() < 1e-6,
                    "{variant}/{scale}/{state}: rifle {}",
                    p1.sub(p0).dot(axis)
                );
                for i in 0..2 {
                    let contact = f.model.graph.get_world_position(e.hand_contacts[i]);
                    let anchor =
                        f.model.graph.local_to_world(gun, e.weapon.anchor(if i == 0 { "fore" } else { "grip" }));
                    let miss = contact.sub(anchor).length();
                    worst_contact = worst_contact.max(miss);
                    assert!(miss < 1e-12);
                    let sh = f.model.graph.get_world_position(e.shoulders[i]);
                    let el = f.model.graph.get_world_position(e.elbows[i]);
                    let wr = f.model.graph.get_world_position(e.wrists[i]);
                    assert!((sh.sub(el).length() - 0.30 * scale).abs() < 1e-12);
                    assert!((wr.sub(el).length() - 0.27 * scale).abs() < 1e-12);
                    let flex = el.sub(sh).normalize().dot(wr.sub(el).normalize()).clamp(-1.0, 1.0).acos().to_degrees();
                    assert!(flex < 145.0, "elbow {flex}");
                }
                let mesh = f.model.graph[f.arms].children()[0];
                let geo = &f.model.scene.meshes[&mesh].geometry;
                let tag = geo.attribute("aNativeHand").unwrap();
                let pos = geo.position();
                let mut nearest = f64::INFINITY;
                let mut inside = 0;
                let mut count = 0;
                for i in 0..pos.count() {
                    if tag.get_x(i) != 1.0 {
                        continue;
                    }
                    let v = Vector3::new(pos.get_x(i), pos.get_y(i), pos.get_z(i))
                        .apply_matrix4(&f.model.graph[mesh].matrix_world)
                        .apply_matrix4(&inverse);
                    if v.z < -0.425 || v.z > -0.17 {
                        continue;
                    }
                    let d = (v.x * v.x + (v.y + 0.072) * (v.y + 0.072)).sqrt() - 0.028;
                    nearest = nearest.min(d.abs());
                    if d < -0.003 {
                        inside += 1;
                    }
                    count += 1;
                }
                assert!(
                    count > 0 && nearest < 0.004 && inside == 0,
                    "{variant}/{scale}/{state}: built support hand samples{count} nearest{nearest} inside{inside}"
                );
                worst_surface = worst_surface.max(nearest);
                rows += 1;
            }
        }
    }
    println!(
        "crowd {rows} built poses: rifle .9995m, max frame contact {worst_contact}, max nearest support-hand surface {worst_surface}"
    );
}

#[test]
fn native_equipment_is_explicit_and_invalid_statures_are_rejected() {
    assert_eq!(EquipmentProfile::default(), EquipmentProfile::Source);
    let mut lib = FigureLibrary::default();
    let mut human = HumanFigures::default();
    for scale in [f64::NAN, 0.0, -1.0, 0.89, 1.11, f64::INFINITY] {
        assert!(lib.build_marine_with_equipment(0, scale, &mut human, EquipmentProfile::NativeFixedM16).is_err());
    }
    let mut source = lib.build_marine(0, 1.0, &mut human);
    let mut explicit = lib.build_marine_with_equipment(0, 1.0, &mut human, EquipmentProfile::Source).unwrap();
    assert!(source.equipment.is_none() && explicit.equipment.is_none());
    for state in ["stand", "kneel", "prone", "walk", "seated"] {
        source.pose_lite(state, 0.7);
        explicit.pose_lite(state, 0.7);
        source.model.update_matrix_world();
        explicit.model.update_matrix_world();
        let a = source.model.graph.subtree(source.model.root);
        let b = explicit.model.graph.subtree(explicit.model.root);
        assert_eq!(a.len(), b.len());
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(source.model.graph[*a].matrix_world, explicit.model.graph[*b].matrix_world);
            if let Some(g) = source.model.scene.meshes.get(a) {
                assert_eq!(g.geometry.position(), explicit.model.scene.meshes[b].geometry.position());
            }
        }
    }
    let mut colors = vec![];
    for variant in 0..4 {
        let f = lib.build_marine_with_equipment(variant, 1.0, &mut human, EquipmentProfile::NativeFixedM16).unwrap();
        let mesh = f.model.graph[f.arms].children()[0];
        let g = &f.model.scene.meshes[&mesh].geometry;
        let tags = g.attribute("aNativeHand").unwrap();
        let i = (0..tags.count()).find(|i| tags.get_x(*i) == 1.0).unwrap();
        colors.push([
            g.attribute("color").unwrap().get_x(i),
            g.attribute("color").unwrap().get_y(i),
            g.attribute("color").unwrap().get_z(i),
        ]);
        assert_eq!(g.attribute("aFig").unwrap().get_z(i), 0.0, "baked source crowd skin treatment");
    }
    for i in 0..4 {
        for j in 0..i {
            assert_ne!(colors[i], colors[j], "crowd skin variants retained");
        }
    }
}

#[test]
fn retained_crowd_updates_reuse_geometry_and_topology_at_all_frame_rates() {
    let mut lib = FigureLibrary::default();
    let mut human = HumanFigures::default();
    let mut f = lib.build_marine_with_equipment(3, 1.03, &mut human, EquipmentProfile::NativeFixedM16).unwrap();
    let generation = f.model.graph.topology_generation();
    let meshes = f.model.scene.meshes.len();
    assert_eq!(meshes, 7, "six source figure draws plus one baked rifle");
    assert!(
        f.model.scene.meshes.values().map(|m| m.geometry.position().count()).sum::<usize>() <= 8000,
        "crowd vertex budget"
    );
    let p = f.model.scene.meshes[&f.model.graph[f.arms].children()[0]].geometry.position().array.to_f64();
    for fps in [60, 150, 360] {
        for i in 0..fps {
            f.pose_lite("walk", i as f64 / fps as f64 * 6.0);
            f.model.update_matrix_world();
            assert_eq!(f.model.graph.topology_generation(), generation);
            assert_eq!(f.model.scene.meshes.len(), meshes);
        }
    }
    assert_eq!(p, f.model.scene.meshes[&f.model.graph[f.arms].children()[0]].geometry.position().array.to_f64());
}
