//! All six original thirdpersongripbench acceptance groups, including actual skinned-mesh adjacency.
mod pose_support;
use ngc_core::{
    jsmath as m,
    three::{Euler, Quaternion, Vector3},
};
use ngc_infantry::{
    carepose,
    humanfig::HumanFigures,
    rifleman::{RifleEnvironment, Rifleman},
    soldier::Environment,
    soldiermodel::{self, Skeleton},
    weapons::ItemAllocator,
};
use serde_json::{Value, json};
const MODES: [(&str, &str); 6] = [
    ("M16A1", "rifle"),
    ("M16A1/M203", "rifle"),
    ("M16A1/M203", "gl"),
    ("M60", "mg"),
    ("M72A2", "law"),
    ("M1911A1", "pistol"),
];
fn pose(sk: &mut Skeleton, p: &Value, dt: f64, f: &mut HumanFigures) {
    soldiermodel::pose_skeleton(sk, &soldiermodel::make_pose(p), dt, None, f);
}
fn initial(f: &mut HumanFigures) -> Skeleton {
    let mut sk = soldiermodel::build_marine(&json!({"detail":"high","weapon":"M16A1/M203","seed":2}), f);
    let root = sk.bone("root");
    sk.model.graph[root].position = Vector3::new(1.0, 0.2, -2.0);
    sk.model.graph[root].set_rotation(Euler::xyz(0.0, 0.35, 0.0));
    sk
}
fn hands(h: carepose::Hands) -> Value {
    let mut v = json!({"L":h.left,"R":h.right});
    if let Some(x) = h.spine {
        v["spine"] = json!(x);
    }
    if let Some(x) = h.chest {
        v["chest"] = json!(x);
    }
    if let Some(x) = h.dy {
        v["dy"] = json!(x);
    }
    if let Some(x) = h.stand {
        v["stand"] = json!(x);
    }
    v
}
fn finite(sk: &mut Skeleton) {
    let lod = sk.person.as_ref().unwrap().lod;
    let p = sk.model.graph.get_world_position(lod);
    let distance = p.distance_to(Vector3::new(1.0, 1.0, 0.0));
    if let Some((_, levels)) = sk.model.lods.iter().find(|(id, _)| *id == lod) {
        let mut chosen = 0;
        for (i, (_, d)) in levels.iter().enumerate() {
            if distance >= *d {
                chosen = i;
            }
        }
        for (i, (id, _)) in levels.iter().enumerate() {
            sk.model.graph[*id].visible = i == chosen;
        }
    }
    assert!(sk.bones.iter().all(|(_, id)| sk.model.graph[*id].matrix_world.elements.iter().all(|v| v.is_finite())));
    assert!(pose_support::contact::limb_error(sk) < 1e-5);
    assert_eq!(
        sk.person.as_ref().unwrap().meshes.iter().filter(|(_, id)| sk.model.graph[*id].visible).count(),
        1,
        "one active LP body"
    );
}
fn hand_points(sk: &Skeleton, id: ngc_core::three::ObjId, side: &str) -> Vec<Vector3> {
    let index = ngc_infantry::figgeo::FIG_BONES.iter().position(|n| *n == format!("hand{side}")).unwrap();
    let g = &sk.model.scene.meshes[&id].geometry;
    let si = g.attribute("skinIndex").unwrap();
    let sw = g.attribute("skinWeight").unwrap();
    let inv = sk.model.graph[sk.weapon_model.as_ref().unwrap().group].matrix_world.invert();
    let mut points = vec![];
    for i in 0..si.count() {
        let mut w = 0.0;
        for k in 0..4 {
            if si.get_component(i, k) == index as f64 {
                w += sw.get_component(i, k);
            }
        }
        if w > 0.99 {
            points.push(pose_support::contact::vertex(&sk.model, id, i).apply_matrix4(&inv));
        }
    }
    assert!(points.len() > 100);
    points
}
fn tube(p: Vector3, cy: f64, r: f64, z0: f64, z1: f64) -> Option<f64> {
    if p.z < z0 || p.z > z1 { None } else { Some(m::hypot(&[p.x, p.y - cy]) - r) }
}
fn box_distance(p: Vector3, c: Vector3, h: Vector3) -> f64 {
    let q = [(p.x - c.x).abs() - h.x, (p.y - c.y).abs() - h.y, (p.z - c.z).abs() - h.z];
    m::hypot(&q.map(|n| m::max(n, 0.0))) + m::min(m::max(q[0], m::max(q[1], q[2])), 0.0)
}
fn measure(points: &[Vector3], distance: &dyn Fn(Vector3) -> Option<f64>) -> (usize, f64, usize) {
    let (mut inside, mut nearest, mut contacts) = (0, f64::INFINITY, 0);
    for p in points {
        if let Some(d) = distance(*p) {
            if d < -0.003 {
                inside += 1;
            }
            nearest = m::min(nearest, d.abs());
            if d.abs() < 0.003 {
                contacts += 1;
            }
        }
    }
    (inside, nearest, contacts)
}
#[test]
fn original_fitted_contact_at_all_lods_and_transformed_root() {
    let mut f = HumanFigures::new();
    let mut sk = initial(&mut f);
    let mut checked = 0;
    for (key, cls) in &MODES[1..5] {
        sk.set_weapon(Some(key), &mut f);
        pose(&mut sk, &json!({"cls":cls,"ads":1,"weaponState":{"law":1,"lawSights":1,"bipod":0}}), 0.0, &mut f);
        for (lod, id) in &sk.person.as_ref().unwrap().meshes {
            for side in if *cls == "law" { vec!["L", "R"] } else { vec!["L"] } {
                let points = hand_points(&sk, *id, side);
                let distance = |p: Vector3| match *cls {
                    "rifle" => tube(p, -0.122, 0.026, -0.44, -0.2),
                    "gl" => Some(box_distance(p, Vector3::new(0.0, -0.175, -0.066), Vector3::new(0.013, 0.075, 0.033))),
                    "mg" => Some(box_distance(p, Vector3::new(0.0, -0.099, -0.175), Vector3::new(0.026, 0.032, 0.08))),
                    _ => tube(p, -0.07, 0.039, -0.388, 0.268),
                };
                let (inside, nearest, contacts) = measure(&points, &distance);
                assert_eq!(inside, 0, "{key}/{cls}/{lod}/{side}");
                assert!(
                    nearest < 0.004 && contacts > 0,
                    "contact must not float {key}/{lod}/{side}: {nearest}, {contacts}"
                );
                checked += 1;
            }
            if *cls == "rifle" {
                assert_eq!(
                    measure(&hand_points(&sk, *id, "L"), &|p| tube(p, -0.072, 0.03, -0.425, -0.17)).0,
                    0,
                    "M203 upper handguard clear"
                );
            }
        }
        if *cls == "gl" {
            let hand = sk.bone("handR");
            let tip = sk.model.graph.local_to_world(hand, Vector3::new(-0.027, -0.1104, -0.05));
            let w = sk.weapon_model.as_ref().unwrap();
            let at = w.anchor("glTrigger");
            let target = sk.model.graph.local_to_world(w.group, at);
            assert!(tip.distance_to(target) < 0.001, "index contact on original GL trigger anchor");
        }
    }
    println!("PASS original fitted contact {checked} LOD/side surfaces");
}
#[test]
fn original_weapon_modes_postures_actions_keep_rig_and_anchors() {
    let mut f = HumanFigures::new();
    let mut sk = initial(&mut f);
    let mut states = 0;
    for (key, cls) in MODES {
        sk.set_weapon(Some(key), &mut f);
        let raw = sk.weapon_model.as_ref().unwrap().anchors.clone();
        for stance in ["stand", "crouch", "prone", "seat"] {
            for ads in [0, 1] {
                for action in [
                    Value::Null,
                    json!({"name":"reload","p":0.25}),
                    json!({"name":"reload","p":0.75}),
                    json!({"name":"charge","p":0.5}),
                    json!({"name":"checkMag","p":0.5}),
                ] {
                    let seated = stance == "seat";
                    let s = if seated { "stand" } else { stance };
                    let p = json!({"cls":cls,"ads":ads,"stance":s,"stanceFrom":s,"stanceTo":s,"seat":seated,"action":action,"weaponState":{"law":1,"lawSights":1,"bipod":0}});
                    for _ in 0..8 {
                        pose(&mut sk, &p, 0.1, &mut f);
                    }
                    finite(&mut sk);
                    assert_eq!(sk.weapon_model.as_ref().unwrap().anchors, raw, "gameplay anchors unchanged");
                    states += 1;
                }
            }
        }
    }
    assert_eq!(states, 240);
    println!("PASS original240weapon/posture/action states");
}
#[test]
fn original_care_sling_special_and_unarmed_profiles_restore() {
    let mut f = HumanFigures::new();
    let mut sk = initial(&mut f);
    for (key, cls) in &MODES[1..5] {
        sk.set_weapon(Some(key), &mut f);
        let p = json!({"cls":cls,"ads":0.5,"weaponState":{"law":1,"lawSights":1,"bipod":0}});
        for _ in 0..30 {
            pose(&mut sk, &p, 1.0 / 60.0, &mut f);
        }
        let fitted = sk.person.as_ref().unwrap().grip_profiles.clone();
        let actions = [
            json!({"hands":hands(carepose::self_aid_hands("legL",0.3)),"sling":1}),
            json!({"sling":1}),
            json!({"down":true}),
            json!({"climb":0.2,"hands":hands(carepose::climb_hands(0.2)),"sling":1}),
            json!({"swim":{"ph":0.45,"speed":0.8},"hands":hands(carepose::swim_hands(0.45,1.0)),"sling":1}),
        ];
        for extra in actions {
            let mut special = p.clone();
            for (k, v) in extra.as_object().unwrap() {
                special[k] = v.clone();
            }
            for _ in 0..30 {
                pose(&mut sk, &special, 1.0 / 60.0, &mut f);
            }
            assert_eq!(sk.person.as_ref().unwrap().grip_profiles, [None, None]);
            finite(&mut sk);
            for _ in 0..45 {
                pose(&mut sk, &p, 1.0 / 60.0, &mut f);
            }
            assert_eq!(sk.person.as_ref().unwrap().grip_profiles, fitted);
        }
        sk.set_weapon(None, &mut f);
        for _ in 0..30 {
            pose(&mut sk, &json!({}), 1.0 / 60.0, &mut f);
        }
        assert_eq!(sk.person.as_ref().unwrap().grip_profiles, [None, None]);
        for side in ["L", "R"] {
            assert!(sk.model.graph[sk.bone(&format!("hand{side}"))].quaternion().angle_to(Quaternion::IDENTITY) < 1e-6);
        }
        sk.set_weapon(Some(key), &mut f);
        for _ in 0..30 {
            pose(&mut sk, &p, 1.0 / 60.0, &mut f);
        }
        assert_eq!(sk.person.as_ref().unwrap().grip_profiles, fitted);
    }
    println!("PASS original care/sling/special/unarmed and weapon switching restoration");
}
#[test]
fn original_care_entry_and_final_release_continuity() {
    let mut f = HumanFigures::new();
    for (key, cls) in [("M16A1/M203", "rifle"), ("M16A1/M203", "gl"), ("M72A2", "law")] {
        let mut sk = soldiermodel::build_marine(&json!({"detail":"low","weapon":key,"seed":2}), &mut f);
        let p = json!({"cls":cls,"ads":0.5,"weaponState":{"law":1,"lawSights":1,"bipod":0}});
        for _ in 0..20 {
            pose(&mut sk, &p, 1.0 / 60.0, &mut f);
        }
        let hand = sk.bone("handL");
        let mut prev = sk.model.graph.get_world_position(hand);
        let mut aid = p.clone();
        aid["hands"] = hands(carepose::self_aid_hands("legL", 0.3));
        aid["sling"] = json!(1);
        pose(&mut sk, &aid, 1.0 / 60.0, &mut f);
        let cur = sk.model.graph.get_world_position(hand);
        let entry = cur.distance_to(prev);
        assert!(entry < 0.03, "care entry pop {key}/{cls}: {entry}");
        for _ in 0..25 {
            pose(&mut sk, &aid, 1.0 / 60.0, &mut f);
        }
        prev = sk.model.graph.get_world_position(hand);
        let mut exit = vec![];
        for _ in 0..20 {
            pose(&mut sk, &p, 1.0 / 60.0, &mut f);
            let cur = sk.model.graph.get_world_position(hand);
            exit.push(cur.distance_to(prev));
            prev = cur;
        }
        assert!(exit[15] < 0.005, "final care release pop {key}/{cls}: {}", exit[15]);
        println!("PASS original {key}/{cls} care entry{entry}, final{}", exit[15]);
    }
}
struct Empty;
impl Environment for Empty {}
impl RifleEnvironment for Empty {}
#[test]
fn original_shared_projection_of_real_rifleman_gl_and_law() {
    let mut allocator = ItemAllocator::default();
    let (mut r, mut inventory) = Rifleman::simple(&json!({"loadout":"range"}), &mut allocator);
    r.step(1.0 / 60.0, &json!({"actions":["gl"]}), &mut Empty, &json!({}), &mut inventory);
    let mut p = soldiermodel::make_pose(&json!({"ads":1}));
    soldiermodel::apply_rifleman_weapon_pose(&mut p, &r);
    assert_eq!(p["cls"], "gl");
    let mut f = HumanFigures::new();
    let mut sk = initial(&mut f);
    sk.set_weapon(Some("M16A1/M203"), &mut f);
    pose(&mut sk, &p, 0.0, &mut f);
    let tip = sk.model.graph.local_to_world(sk.bone("handR"), Vector3::new(-0.027, -0.1104, -0.05));
    let w = sk.weapon_model.as_ref().unwrap();
    let target = sk.model.graph.local_to_world(w.group, w.anchor("glTrigger"));
    assert!(tip.distance_to(target) < 0.001);
    r.state["slot"] = json!(2);
    r.state["glMode"] = json!(false);
    r.step(1.0 / 60.0, &json!({"actions":["law"]}), &mut Empty, &json!({}), &mut inventory);
    for _ in 0..200 {
        r.step(1.0 / 60.0, &json!({}), &mut Empty, &json!({}), &mut inventory);
    }
    let mut p = soldiermodel::make_pose(&json!({"ads":1}));
    soldiermodel::apply_rifleman_weapon_pose(&mut p, &r);
    assert_eq!(r.carrier().unwrap().state["law"], "extended");
    assert_eq!(p["weaponState"]["law"], 1);
    sk.set_weapon(Some("M72A2"), &mut f);
    pose(&mut sk, &p, 0.0, &mut f);
    let w = sk.weapon_model.as_ref().unwrap();
    assert_eq!(sk.model.graph[w.part("inner").unwrap()].position.z, 0.378);
    assert_eq!(sk.model.graph[w.part("frontSight").unwrap()].rotation().x, 0.0);
    println!("PASS original real Rifleman GL index and LAW deployment projection");
}
struct HandTriangle {
    triangle: ngc_core::three::Triangle,
    bounds: ngc_core::three::Box3,
}
fn hand_triangles(sk: &Skeleton, id: ngc_core::three::ObjId, side: &str) -> Vec<HandTriangle> {
    use ngc_core::three::{Box3, Triangle};
    use std::collections::{HashMap, HashSet};
    let g = &sk.model.scene.meshes[&id].geometry;
    let si = g.attribute("skinIndex").unwrap();
    let sw = g.attribute("skinWeight").unwrap();
    let bone = ngc_infantry::figgeo::FIG_BONES.iter().position(|name| *name == format!("hand{side}")).unwrap();
    let mut ids = HashSet::new();
    for i in 0..si.count() {
        let mut w = 0.0;
        for k in 0..4 {
            if si.get_component(i, k) == bone as f64 {
                w += sw.get_component(i, k);
            }
        }
        if w > 0.99 {
            ids.insert(i);
        }
    }
    assert!(ids.len() > 100);
    let inverse = sk.model.graph[sk.weapon_model.as_ref().unwrap().group].matrix_world.invert();
    let index = g.index.as_ref().unwrap();
    let mut vertices = HashMap::new();
    let mut triangles = vec![];
    for j in (0..index.count()).step_by(3) {
        let ii = [index.get_x(j) as usize, index.get_x(j + 1) as usize, index.get_x(j + 2) as usize];
        if ii.iter().any(|i| !ids.contains(i)) {
            continue;
        }
        let points = ii.map(|i| {
            *vertices
                .entry(i)
                .or_insert_with(|| pose_support::contact::vertex(&sk.model, id, i).apply_matrix4(&inverse))
        });
        triangles.push(HandTriangle {
            triangle: Triangle::new(points[0], points[1], points[2]),
            bounds: Box3::from_points(&points),
        });
    }
    triangles
}
fn mesh_distance(triangles: &[HandTriangle], p: Vector3) -> f64 {
    let ray = ngc_core::three::Ray::new(p, Vector3::new(1.0, 0.193, 0.071).normalize());
    let mut best = f64::INFINITY;
    let mut crossings = vec![];
    for row in triangles {
        if row.bounds.distance_to_point(p) <= best {
            let closest = row.triangle.closest_point_to_point(p);
            best = m::min(best, p.distance_to(closest));
        }
        if ray.intersects_box(&row.bounds) {
            if let Some(hit) = ray.intersect_triangle(row.triangle.a, row.triangle.b, row.triangle.c, false) {
                crossings.push(hit.distance_to(p));
            }
        }
    }
    crossings.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let unique = crossings.iter().enumerate().filter(|(i, d)| *i == 0 || **d - crossings[*i - 1] > 1e-7).count();
    best * if unique % 2 == 1 { -1.0 } else { 1.0 }
}
#[test]
fn original_actual_bipod_and_law_sling_clear_skinned_hand_triangles() {
    let mut f = HumanFigures::new();
    let mut sk = initial(&mut f);
    let mut checked = 0;
    for key in ["M60", "M72A2"] {
        sk.set_weapon(Some(key), &mut f);
        pose(
            &mut sk,
            &json!({"cls":if key=="M60"{"mg"}else{"law"},"ads":1,"weaponState":{"law":1,"lawSights":1,"bipod":0}}),
            0.0,
            &mut f,
        );
        let w = sk.weapon_model.as_ref().unwrap();
        let part = if key == "M60" {
            w.part("bipod").unwrap()
        } else {
            sk.model.graph.subtree(w.group).into_iter().find(|id| sk.model.graph[*id].name == "outerMesh").unwrap()
        };
        let inverse = sk.model.graph[w.group].matrix_world.invert();
        let mut points = vec![];
        for id in sk.model.graph.subtree(part) {
            if let Some(mesh) = sk.model.scene.meshes.get(&id) {
                let p = mesh.geometry.position();
                for i in 0..p.count() {
                    let q = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
                    if key == "M72A2" && !(q.x > 0.04 && q.y <= 0.0 && q.y >= -0.03 && q.z >= -0.34 && q.z <= 0.20) {
                        continue;
                    }
                    points.push(q.apply_matrix4(&sk.model.graph[id].matrix_world).apply_matrix4(&inverse));
                }
            }
        }
        assert!(points.len() > 100, "sampled actual adjacent geometry");
        for (lod, id) in &sk.person.as_ref().unwrap().meshes {
            for side in if key == "M60" { vec!["L"] } else { vec!["L", "R"] } {
                let triangles = hand_triangles(&sk, *id, side);
                let q = measure(&points, &|p| Some(mesh_distance(&triangles, p)));
                assert_eq!(q.0, 0, "{key}/{side}/{lod} adjacent part enters hand");
                checked += 1;
                println!(
                    "PASS original actual adjacent {key}/{side}/{lod}: samples{}, inside{}, nearest{}",
                    points.len(),
                    q.0,
                    q.1
                );
            }
        }
    }
    assert_eq!(checked, 9);
}
