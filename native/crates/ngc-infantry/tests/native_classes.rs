use ngc_infantry::{classes::*, inventory::Inventory, medical::Medical, weapons::ItemAllocator};
use serde_json::json;
fn context() -> CareContext {
    CareContext {
        actor_able: true,
        actor_id: 1,
        patient_id: 2,
        patient_side: Side::One,
        distance_m: 1.0,
        patient_root: None,
    }
}
#[test]
fn ten_real_class_loadouts_have_owned_items_ammo_side_and_distinct_equipment() {
    assert_eq!(ClassProfile::default(), ClassProfile::Source);
    assert_eq!(SpecialistProfile::default(), SpecialistProfile::Source);
    let mut inv = Inventory::default();
    assert_eq!(build_kit(ClassProfile::Source, Side::One, Class::Medic, &mut inv).unwrap_err(), ClassError::Disabled);
    assert!(inv.items.is_empty());
    assert_eq!(inv.allocation, 1);
    for side in [Side::One, Side::Two] {
        for class in Class::ALL {
            let kit = build_kit(ClassProfile::NativeCombinedArms, side, class, &mut inv).unwrap();
            let primary = inv.slot(kit.root, "primary").unwrap();
            assert_eq!(inv.items[primary].data["id"], specification(class).primary_item);
            let rounds = inv.count_rounds(kit.root, if class == Class::Gunner { "762n" } else { "556" });
            assert!(rounds > 0.0);
            let mass = inv.weight(kit.root);
            let (r, bridge) = kit.attach(&json!({"id":99,"side":0}), &mut inv, &mut ItemAllocator::default());
            assert_eq!(r.state["side"], side.id());
            assert_eq!(r.slots[0].binding, Some(primary));
            assert_eq!(bridge.root, kit.root);
            let chambered = r
                .slots
                .iter()
                .filter(|w| {
                    w.state["chamber"]["state"] == "live"
                        && w.state["chamber"]["round"] == if class == Class::Gunner { "M80" } else { "M193" }
                })
                .count() as f64;
            assert_eq!(
                inv.count_rounds(kit.root, if class == Class::Gunner { "762n" } else { "556" }) + chambered,
                rounds
            );
            assert_eq!(r.state["kitKg"].as_f64(), Some(0.0), "inventory-backed path supplies its own mass");
            assert!(mass > 10.0 && mass < 60.0);
            match class {
                Class::Rifleman => assert!(inv.slot(kit.root, "secondary").is_some()),
                Class::Gunner => assert_eq!(inv.items[primary].data["id"], "m60"),
                Class::Sniper => {
                    assert!(kit.optic.is_some());
                    assert!(inv.find(kit.root, |_, it, _| it.data["id"] == "m67").is_none());
                    assert_eq!(inv.find_all(kit.root, |_, it, _| it.data["id"] == "mag_m16_20").len(), 5);
                }
                Class::Medic => assert!(inv.find(kit.root, |_, it, _| it.data["id"] == "unit1_bag").is_some()),
                Class::Engineer => assert_eq!(inv.find_all(kit.root, |_, it, _| it.data["id"] == "m67").len(), 4),
            }
        }
    }
    for class in Class::ALL {
        assert_eq!(class.field_role() == "doc", class == Class::Medic);
        assert_eq!(class.care_skill() == "corpsman", class == Class::Medic);
        let marine = ngc_infantry::marine::Marine::new(&json!({"role":class.field_role()}), None);
        assert!(marine.state["mags"].as_f64().is_some_and(|n| n > 0.0), "native class maps to a real Source role");
        for side in [Side::One, Side::Two] {
            let kit = build_kit(ClassProfile::NativeCombinedArms, side, class, &mut inv).unwrap();
            let primary = inv.slot(kit.root, "primary");
            let rich = kit.attach_rich(&json!({"id":13,"seed":7}), &mut inv, &mut ItemAllocator::default());
            assert_eq!(rich.bridge.root, kit.root);
            assert_eq!(rich.rifleman.slots[0].binding, primary);
            assert_eq!(rich.rifleman.state["side"], side.id());
            assert_eq!(rich.unit["side"], side.id());
            assert_eq!(rich.medical.state["skill"], class.care_skill());
            assert_eq!(
                rich.pose_source().weapon.as_deref(),
                Some(if class == Class::Gunner { "M60" } else { "M16A1" })
            );
            if class == Class::Rifleman || class == Class::Engineer {
                assert!(inv.slot(kit.root, "secondary").is_some());
            }
        }
    }
    for task in [LaterTask::Repair, LaterTask::Mortar, LaterTask::Designator] {
        assert!(!later_task(task).implemented);
    }
    assert_eq!(later_task(LaterTask::Repair).qualified_class, Class::Engineer);
}
#[test]
fn optic_is_an_explicit_original_view_requirement_with_real_angular_magnification() {
    let optic = specification(Class::Sniper).optic.unwrap();
    for degrees in [60.0f64, 90.0, 110.0] {
        let base = degrees.to_radians();
        let fov = optic.vertical_fov(base).unwrap();
        assert!(((base * 0.5).tan() / (fov * 0.5).tan() - 4.0).abs() < 1e-12);
    }
    assert_eq!(optic.eye_relief_m, 0.08);
    for f in [0.0, -1.0, f64::NAN, f64::INFINITY, std::f64::consts::PI] {
        assert!(optic.vertical_fov(f).is_none());
    }
}
#[test]
fn only_medic_can_start_advanced_treatment_and_revive_consumes_real_supplies() {
    let mut inv = Inventory::default();
    let medic = build_kit(ClassProfile::NativeCombinedArms, Side::One, Class::Medic, &mut inv).unwrap();
    let mut ordinary = medic.clone();
    ordinary.class = Class::Rifleman;
    let mut patient = Medical::new(&json!({}), 42);
    patient.state["ko"] = json!(30);
    patient.state["unconscious"] = json!(true);
    patient.state["conscious"] = json!(0);
    let iv = inv.find(medic.root, |_, it, _| it.data["id"] == "iv_lr").unwrap();
    let original = patient.state.clone();
    assert_eq!(
        start_treatment(
            SpecialistProfile::NativeSpecialists,
            &ordinary,
            &mut patient,
            &inv,
            iv,
            Some("armL"),
            context()
        ),
        Err(CareError::MedicOnly)
    );
    assert_eq!(
        start_revive(SpecialistProfile::NativeSpecialists, &ordinary, &mut patient, &inv, context()),
        Err(CareError::MedicOnly)
    );
    assert_eq!(patient.state, original);
    let supply = inv.find(medic.root, |_, it, _| it.data["id"] == "ammonia").unwrap();
    let supply_before = inv.num(supply, "n");
    let result = start_revive(SpecialistProfile::NativeSpecialists, &medic, &mut patient, &inv, context()).unwrap();
    assert_eq!(result["action"], "rouse");
    let hp = patient.state["regions"].clone();
    for _ in 0..1200 {
        patient.update_with_inventory(0.01, &json!({}), &mut inv);
    }
    assert_eq!(patient.state["unconscious"], false);
    for region in ngc_infantry::medical::REGIONS {
        assert_eq!(patient.state["regions"][region]["hp"], hp[region]["hp"]);
    }
    assert_eq!(inv.num(supply, "n"), supply_before - 1.0);
}
#[test]
fn native_care_rejects_dead_unstable_far_hostile_and_unowned_actions_without_mutation() {
    let mut inv = Inventory::default();
    let kit = build_kit(ClassProfile::NativeCombinedArms, Side::One, Class::Medic, &mut inv).unwrap();
    for change in [json!({"dead":true}), json!({"spo2":80}), json!({"vol":100}), json!({"ko":0})] {
        let mut m = Medical::new(&json!({}), 7);
        m.state["unconscious"] = json!(true);
        m.state["ko"] = json!(30);
        for (k, v) in change.as_object().unwrap() {
            m.state[k] = v.clone();
        }
        let before = m.state.clone();
        assert_eq!(
            start_revive(SpecialistProfile::NativeSpecialists, &kit, &mut m, &inv, context()),
            Err(CareError::NotRevivable)
        );
        assert_eq!(m.state, before);
    }
    let mut m = Medical::new(&json!({}), 9);
    m.state["unconscious"] = json!(true);
    m.state["ko"] = json!(30);
    for (c, expected) in [
        (CareContext { distance_m: f64::NAN, ..context() }, CareError::OutOfReach),
        (CareContext { distance_m: 99.0, ..context() }, CareError::OutOfReach),
        (CareContext { actor_able: false, ..context() }, CareError::Unable),
        (CareContext { patient_side: Side::Two, ..context() }, CareError::OtherSide),
    ] {
        let before = m.state.clone();
        assert_eq!(start_revive(SpecialistProfile::NativeSpecialists, &kit, &mut m, &inv, c), Err(expected));
        assert_eq!(m.state, before);
    }
    assert_eq!(
        start_treatment(SpecialistProfile::NativeSpecialists, &kit, &mut m, &inv, usize::MAX, None, context()),
        Err(CareError::MissingSupply)
    );
}

#[test]
fn all_classes_retain_basic_first_aid_and_source_profile_does_not_start_actions() {
    for class in Class::ALL {
        let mut inv = Inventory::default();
        let kit = build_kit(ClassProfile::NativeCombinedArms, Side::One, class, &mut inv).unwrap();
        let dressing = inv.find(kit.root, |_, it, _| it.data["id"] == "dressing_field").unwrap();
        let mut patient = Medical::new(&json!({}), 4);
        patient.add_bleed("armL", "forearm", "venous", 40.0, "external", "test");
        let before = patient.state.clone();
        assert_eq!(
            start_treatment(SpecialistProfile::Source, &kit, &mut patient, &inv, dressing, Some("armL"), context()),
            Err(CareError::Disabled)
        );
        assert_eq!(patient.state, before);
        assert!(
            start_treatment(
                SpecialistProfile::NativeSpecialists,
                &kit,
                &mut patient,
                &inv,
                dressing,
                Some("armL"),
                context()
            )
            .is_ok()
        );
        assert_eq!(patient.state["action"]["by"]["skill"], class.care_skill());
    }
}

#[test]
fn rifleman_class_binding_keeps_existing_squad_and_fireteam_duties() {
    for role in ["sl", "tl", "ar", "aar"] {
        let mut inv = Inventory::default();
        let kit = build_kit(ClassProfile::NativeCombinedArms, Side::One, Class::Rifleman, &mut inv).unwrap();
        let rich = kit.attach_rich(&json!({"id":1,"role":role}), &mut inv, &mut ItemAllocator::default());
        assert_eq!(rich.unit["role"], role);
        assert_eq!(rich.unit["nativeClass"], "rifleman");
        assert_eq!(rich.pose_source().weapon.as_deref(), Some("M16A1"));
    }
}
