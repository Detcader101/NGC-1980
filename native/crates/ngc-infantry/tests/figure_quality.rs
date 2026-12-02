//! Original figurequalitybench cabin lifecycle and seated M16 contact assertions, unchanged bounds.
use ngc_core::{jsmath as m, three::Vector3};
use ngc_geo::Model;
use ngc_infantry::{figures::FigureLibrary, humanfig::HumanFigures, soldiermodel};
use serde_json::json;
fn visible(m: &Model, id: ngc_core::three::ObjId) -> bool {
    let mut at = Some(id);
    while let Some(id) = at {
        if !m.graph[id].visible {
            return false;
        }
        at = m.graph[id].parent();
    }
    true
}
fn vertex(m: &Model, id: ngc_core::three::ObjId, i: usize) -> Vector3 {
    let g = &m.scene.meshes[&id].geometry;
    let p = g.position();
    let base = Vector3::new(p.get_x(i), p.get_y(i), p.get_z(i));
    let mut v = base;
    if let Some((_, targets)) = m.morph_targets.iter().find(|(obj, _)| *obj == id) {
        for (k, target) in targets.attributes[0].1.iter().enumerate() {
            let delta = Vector3::new(target.get_x(i), target.get_y(i), target.get_z(i));
            let delta = if targets.relative { delta } else { delta.sub(base) };
            v = v.add_scaled_vector(delta, targets.influences[k]);
        }
    }
    let skin = m.skins.iter().find(|s| s.mesh == id).unwrap();
    let base = v.apply_matrix4(&skin.bind_matrix);
    let si = g.attribute("skinIndex").unwrap();
    let sw = g.attribute("skinWeight").unwrap();
    let mut result = Vector3::ZERO;
    for k in 0..4 {
        let w = sw.get_component(i, k);
        if w != 0.0 {
            let j = si.get_component(i, k) as usize;
            let matrix = m.graph[skin.bones[j]].matrix_world.multiply(&skin.inverse_bind_matrices[j]);
            result = result.add_scaled_vector(base.apply_matrix4(&matrix), w);
        }
    }
    result.apply_matrix4(&skin.bind_matrix_inverse).apply_matrix4(&m.graph[id].matrix_world)
}
#[test]
fn original_cabin_visibility_reuse_and_floor_clearance() {
    let mut library = FigureLibrary::default();
    let mut figures = HumanFigures::new();
    let mut f = library.build_marine(2, 1.0, &mut figures);
    f.pose("seated", 0.0, &mut figures);
    f.model.update_matrix_world();
    let actor = f.seated.unwrap();
    assert_eq!(f.model.graph[actor].name, "soldier", "seated passenger uses production rig");
    for (_, levels) in f.model.lods.clone() {
        let camera = Vector3::new(0.0, 1.5, 2.0);
        let root = f.model.graph[actor].matrix_world;
        let d = camera.distance_to(Vector3::from_matrix_position(&root));
        let mut chosen = 0;
        for (i, (_, distance)) in levels.iter().enumerate() {
            if d >= *distance {
                chosen = i;
            }
        }
        for (i, (id, _)) in levels.iter().enumerate() {
            f.model.graph[*id].visible = i == chosen;
        }
    }
    let (mut hands, mut weapons, mut skins) = (0, 0, 0);
    let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
    for id in f.model.graph.subtree(f.model.root) {
        if !visible(&f.model, id) {
            continue;
        }
        let name = &f.model.graph[id].name;
        if name == "M16A1" {
            weapons += 1;
        }
        if name == "handL" || name == "handR" {
            hands += 1;
        }
        if f.model.skins.iter().any(|s| s.mesh == id) {
            skins += 1;
            for i in 0..f.model.scene.meshes[&id].geometry.position().count() {
                let v = vertex(&f.model, id, i);
                min_y = m::min(min_y, v.y);
                max_y = m::max(max_y, v.y);
            }
        }
    }
    assert_eq!(skins, 1);
    assert_eq!(hands, 2);
    assert_eq!(weapons, 1);
    assert!(min_y >= -0.01, "passenger floor clearance {min_y}");
    let children = f.model.graph[f.model.root].children().len();
    let objects = f.model.graph.subtree(f.model.root).len();
    for state in ["stand", "seated", "walk", "seated", "dead", "stand"] {
        f.pose(state, 0.0, &mut figures);
        assert_eq!(f.model.graph[actor].visible, state == "seated");
        assert_eq!(f.model.graph[f.model.root].children().len(), children, "no repeated allocation");
        assert_eq!(f.model.graph.subtree(f.model.root).len(), objects);
    }
    for lod in ["hero", "near", "crew", "crowd", "far", "mid"] {
        let g = figures
            .marine_geometry(&json!({"lod":lod,"face":0,"sleeves":"rolled","vest":true,"helmet":true,"pack":false}));
        assert!(g.index.as_ref().unwrap().count() > 0);
    }
    println!(
        "PASS original cabin visibility/reuse/floor, hands{hands} rifle{weapons} skinMeshes{skins} y[{min_y},{max_y}]"
    );
}
#[test]
fn original_seated_handguard_contacts() {
    let mut figures = HumanFigures::new();
    let mut sk = soldiermodel::build_marine(&json!({"seed":2,"detail":"high"}), &mut figures);
    soldiermodel::pose_initial_seat(&mut sk, &mut figures);
    sk.update_matrices();
    let weapon = sk.weapon_model.as_ref().unwrap().group;
    let inverse = sk.model.graph[weapon].matrix_world.invert();
    for side in ["L", "R"] {
        let bi = ngc_infantry::figgeo::FIG_BONES.iter().position(|n| *n == format!("hand{side}")).unwrap();
        for (lod, id) in &sk.person.as_ref().unwrap().meshes {
            let g = &sk.model.scene.meshes[id].geometry;
            let si = g.attribute("skinIndex").unwrap();
            let sw = g.attribute("skinWeight").unwrap();
            let (mut nearest, mut inside, mut contacts) = (f64::INFINITY, 0, 0);
            for i in 0..si.count() {
                let mut w = 0.0;
                for k in 0..4 {
                    if si.get_component(i, k) == bi as f64 {
                        w += sw.get_component(i, k);
                    }
                }
                if w < 0.99 {
                    continue;
                }
                let point = vertex(&sk.model, *id, i).apply_matrix4(&inverse);
                if point.z < -0.425 || point.z > -0.17 {
                    continue;
                }
                let distance = m::hypot2(point.x, point.y + 0.072) - 0.028;
                nearest = m::min(nearest, distance.abs());
                if distance < -0.003 {
                    inside += 1;
                }
                if distance.abs() < 0.003 {
                    contacts += 1;
                }
            }
            assert_eq!(inside, 0);
            assert!(nearest < 0.004 && contacts > 0, "{lod} seated support hand must contact handguard");
            println!("PASS original seated M16 {lod}/{side}: inside{inside} nearest{nearest} contacts{contacts}");
        }
    }
}
