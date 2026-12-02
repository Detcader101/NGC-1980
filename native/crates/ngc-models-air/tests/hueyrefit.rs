//! The UH-1H's native refit (`hueyrefit`, models-audit-air goal 3): the doorway, the ceiling and the skids where TM
//! 55-1520-210-10 puts them, the animation intact, the port untouched.
use ngc_core::three::Vector3;
use ngc_models_air::hueycabin::CABIN;
use ngc_models_air::hueyhifi::{DOORWAY_Z, HueyLook, build_huey_hifi};
use ngc_models_air::hueymodel::HUEY;
use ngc_models_air::hueyrefit::{CEILING_Y, DOOR_HZ, HEADER_Y, build_huey_hifi_native};
use ngc_models_air::measure::Soup;

const X_IN: Vector3 = Vector3 { x: -1.0, y: 0.0, z: 0.0 };

fn hits(s: &Soup, y: f64, z: f64) -> Option<String> {
    s.ray(Vector3::new(3.0, y, z), X_IN).filter(|h| h.1.x > 0.9).map(|h| h.2.to_string())
}

#[test]
fn doorway_ceiling_and_skids_to_the_tm() {
    let mut hf = build_huey_hifi_native(&HUEY);
    // doors closed for the doorway's checks
    hf.animate(&HueyLook { cargo_door: Some(0.0), ..Default::default() }, 0.0, 0.0, false);
    let all = Soup::of(&mut hf.model, &|_| true);
    let refit = all.filter(&|p: &str| p.contains("doorwayRefit"));
    // the bands the refit closes are skin now; the new opening is not touched by them
    for z in [DOORWAY_Z - 0.6, DOORWAY_Z, DOORWAY_Z + 0.6] {
        assert!(hits(&refit, HEADER_Y + 0.06, z).is_some(), "header closed at z {z}");
        assert!(hits(&refit, HEADER_Y - 0.03, z).is_none(), "opening clear under the header at z {z}");
    }
    for y in [-0.9, -0.4, 0.0] {
        assert!(hits(&refit, y, DOORWAY_Z - DOOR_HZ - 0.02).is_some(), "front jamb closed at y {y}");
        assert!(hits(&refit, y, DOORWAY_Z + DOOR_HZ + 0.02).is_some(), "aft jamb closed at y {y}");
        assert!(hits(&refit, y, DOORWAY_Z + DOOR_HZ - 0.03).is_none(), "opening clear inside the aft jamb at y {y}");
    }
    // the closed doors cover the new opening and no more
    let door = all.filter(&|p: &str| p.ends_with("cargoDoorR/cargoDoor")).bounds();
    assert!(
        (door.min.z - (DOORWAY_Z - DOOR_HZ)).abs() < 0.01 && (door.max.z - (DOORWAY_Z + DOOR_HZ)).abs() < 0.01,
        "{door:?}"
    );
    assert!(door.max.y > HEADER_Y && door.max.y < HEADER_Y + 0.08, "door top {}", door.max.y);
    // the ceiling: 1.36 m over the floor, over the troop seats
    let up = all.ray(Vector3::new(0.3, -0.9, -0.2), Vector3::new(0.0, 1.0, 0.0)).unwrap();
    assert!(up.2.ends_with("cabinCeiling") && (up.1.y - CEILING_Y).abs() < 1e-6, "{up:?}");
    // the seated passenger figure (the cabin's Marines: ngc-infantry FigureLibrary, pose seated, boots on the floor)
    let mut library = ngc_infantry::figures::FigureLibrary::default();
    let mut figures = ngc_infantry::humanfig::HumanFigures::new();
    let mut f = library.build_marine(2, 1.0, &mut figures);
    f.pose("seated", 0.0, &mut figures);
    let seated = Soup::of(&mut f.model, &|_| true).bounds();
    let clear = CEILING_Y - CABIN.floor - (seated.max.y - seated.min.y);
    assert!(clear > 0.005, "the seated Marine clears the ceiling: {clear:.3} m");
    // the skids: 8 ft 6.6 in over the tubes
    let g = HUEY.ground;
    let sk = all.in_box(Vector3::new(-2.0, g, -2.5), Vector3::new(2.0, g + 0.12, 1.0));
    assert!(((sk.max.x - sk.min.x) - 2.606).abs() < 0.005, "skids {}", sk.max.x - sk.min.x);
    // the doors still slide: open, they lie aft of the doorway along the lowered track
    hf.animate(&HueyLook { cargo_door: Some(1.0), ..Default::default() }, 0.0, 0.0, false);
    let open = Soup::of(&mut hf.model, &|p: &str| p.ends_with("cargoDoorR/cargoDoor")).bounds();
    assert!((open.min.z - (door.min.z + 1.82)).abs() < 1e-6, "{open:?}");
    println!(
        "PASS refit: door {:.3} x {:.3} m, ceiling {:.3} m over the floor, skids {:.3} m",
        2.0 * DOOR_HZ,
        HEADER_Y - CABIN.floor,
        CEILING_Y - CABIN.floor,
        sk.max.x - sk.min.x
    );
}

#[test]
fn the_port_is_untouched() {
    // the refit works on its own copy: the port's buffers are what the golden test pins
    let a = build_huey_hifi(&HUEY);
    let b = build_huey_hifi_native(&HUEY);
    let named = |m: &ngc_geo::Model, n: &str| m.meshes().into_iter().filter(|(id, _)| m.graph[*id].name == n).count();
    assert_eq!(named(&a.model, "cabinCeiling"), 0);
    assert_eq!(named(&b.model, "cabinCeiling"), 1);
    assert_eq!(b.model.meshes().len(), a.model.meshes().len() + 3);
}
