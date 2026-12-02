use ngc_core::three::{Euler, Vector3};
use ngc_infantry::{
    figures::{EquipmentProfile, FigureLibrary, GroundProfile},
    humanfig::HumanFigures,
};
#[test]
fn built_kneel_and_prone_are_supported_without_sinking_or_rescaling_equipment() {
    let mut lib = FigureLibrary::default();
    let mut human = HumanFigures::default();
    let mut rows = 0;
    for variant in 0..4 {
        for scale in [0.90, 0.95, 1.0, 1.05, 1.10] {
            let mut f =
                lib.build_marine_with_equipment(variant, scale, &mut human, EquipmentProfile::NativeFixedM16).unwrap();
            lib.prepare_ground_contacts(&mut f, &mut human).unwrap();
            let generation = f.model.graph.topology_generation();
            let root = f.model.root;
            f.model.graph[root].position = Vector3::new(17.0, 8.0, -25.0);
            f.model.graph[root].set_rotation(Euler::xyz(0.0, 1.3, 0.0));
            for (state, index) in [("kneel", 0), ("aim", 0), ("prone", 1)] {
                f.pose_lite_with_ground_profile(state, 0.7, GroundProfile::NativeGroundContact).unwrap();
                f.model.update_matrix_world();
                let pose = f.ground_poses().unwrap()[index];
                assert!(f.model.graph[pose.root].visible);
                assert!(!f.model.graph[f.body].visible);
                let inv = f.model.graph[pose.weapon].matrix_world.invert();
                let geo = &f.model.scene.meshes[&pose.body].geometry;
                let p = geo.position();
                let tag = geo.attribute("aNativeGroundPart").unwrap();
                let mut min = f64::INFINITY;
                let mut support = f64::INFINITY;
                let mut nearest = f64::INFINITY;
                let mut hand_inside = 0;
                let mut ymax = f64::NEG_INFINITY;
                for i in 0..p.count() {
                    let world = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i))
                        .apply_matrix4(&f.model.graph[pose.body].matrix_world);
                    min = min.min(world.y - 8.0);
                    ymax = ymax.max(world.y - 8.0);
                    if tag.get_x(i) == 1.0 || tag.get_x(i) == 2.0 {
                        support = support.min(world.y - 8.0);
                    }
                    if tag.get_x(i) == 3.0 {
                        let v = world.apply_matrix4(&inv);
                        if (-0.425..=-0.17).contains(&v.z) {
                            let d = (v.x * v.x + (v.y + 0.072) * (v.y + 0.072)).sqrt() - 0.028;
                            nearest = nearest.min(d.abs());
                            if d < -0.003 {
                                hand_inside += 1;
                            }
                        }
                    }
                }
                let eye = f.model.graph.get_world_position(pose.eye).y - 8.0;
                assert!((min - 0.002).abs() < 1e-6, "{variant}/{scale}/{state} skin min{min}");
                assert!(support < 0.025, "{state} feet/shins float {support}");
                assert!(nearest < 0.004 && hand_inside == 0, "{state} hand gap {nearest} inside {hand_inside}");
                assert!(
                    if index == 0 {
                        eye > 0.9 * scale && eye < 1.4 * scale
                    } else {
                        eye > 0.3 * scale && eye < 0.65 * scale
                    },
                    "{state} eye{eye}"
                );
                let mesh = f.model.graph[pose.weapon].children()[0];
                let gun = &f.model.scene.meshes[&mesh].geometry;
                let gp = gun.position();
                let mut gun_min = f64::INFINITY;
                let mut zlo = f64::INFINITY;
                let mut zhi = f64::NEG_INFINITY;
                for i in 0..gp.count() {
                    let v = Vector3::new(gp.get_x(i), gp.get_y(i), gp.get_z(i));
                    zlo = zlo.min(v.z);
                    zhi = zhi.max(v.z);
                    gun_min = gun_min.min(v.apply_matrix4(&f.model.graph[mesh].matrix_world).y - 8.0);
                }
                assert!(gun_min >= 0.0, "{state} rifle below floor {gun_min}");
                assert!((zhi - zlo - 0.9995).abs() < 1e-6);
                for i in 0..2 {
                    let sh = f.model.graph.get_world_position(pose.shoulders[i]);
                    let el = f.model.graph.get_world_position(pose.elbows[i]);
                    let wr = f.model.graph.get_world_position(pose.wrists[i]);
                    assert!((sh.sub(el).length() - 0.30 * scale).abs() < 1e-12);
                    assert!((el.sub(wr).length() - 0.27 * scale).abs() < 1e-12);
                    let contact = f.model.graph.get_world_position(pose.contacts[i]);
                    let anchor = f.model.graph.local_to_world(
                        pose.weapon,
                        f.equipment.as_ref().unwrap().weapon.anchor(if i == 0 { "fore" } else { "grip" }),
                    );
                    assert!(contact.sub(anchor).length() < 1e-12);
                }
                assert_eq!(f.model.graph.topology_generation(), generation);
                println!(
                    "ground {variant}/{scale}/{state}: skin{min:.9} support{support:.9} eye{eye:.9} top{ymax:.9} rifle{gun_min:.9} hand{nearest:.9}"
                );
                rows += 1;
            }
        }
    }
    println!("PASS {rows} actual ground-contact body/equipment poses");
}
#[test]
fn ground_profile_is_explicit_prepared_once_and_source_reentry_restores_visibility() {
    let mut lib = FigureLibrary::default();
    let mut human = HumanFigures::default();
    let mut source = lib.build_marine(0, 1.0, &mut human);
    assert!(lib.prepare_ground_contacts(&mut source, &mut human).is_err());
    assert_eq!(GroundProfile::default(), GroundProfile::Source);
    let mut f = lib.build_marine_with_equipment(0, 1.0, &mut human, EquipmentProfile::NativeFixedM16).unwrap();
    assert!(f.pose_lite_with_ground_profile("prone", 0.0, GroundProfile::NativeGroundContact).is_err());
    lib.prepare_ground_contacts(&mut f, &mut human).unwrap();
    let generation = f.model.graph.topology_generation();
    lib.prepare_ground_contacts(&mut f, &mut human).unwrap();
    assert_eq!(f.model.graph.topology_generation(), generation);
    for fps in [60, 150, 360] {
        for i in 0..fps {
            f.pose_lite_with_ground_profile(
                if i % 2 == 0 { "prone" } else { "kneel" },
                i as f64 / fps as f64,
                GroundProfile::NativeGroundContact,
            )
            .unwrap();
            assert_eq!(f.model.graph.topology_generation(), generation);
        }
    }
    f.pose_lite_with_ground_profile("prone", 0.0, GroundProfile::Source).unwrap();
    assert!(f.model.graph[f.body].visible);
    for p in f.ground_poses().unwrap() {
        assert!(!f.model.graph[p.root].visible);
    }
    f.pose("seated", 0.0, &mut human);
    assert!(!f.model.graph[f.body].visible);
    for p in f.ground_poses().unwrap() {
        assert!(!f.model.graph[p.root].visible);
    }
}
