//! The ported aircraft models parked on WESTGATE's ramp: an F-14A, an F/A-18A, a KC-130R and an SR-71A, gear down,
//! as static displays. They show what the model ports produce; none of them is flown here yet (the jets' player
//! control layer, tomcatplay.js / jetplay.js, is not ported).

use crate::canvas::Draw2d;
use crate::model::{ModelMaterial, spawn_model};
use bevy::prelude::*;
use ngc_geo::Model;
use ngc_models_air::c130model::{C130Look, CREW_HEADS, build_c130_mesh};
use ngc_models_air::jetmodel::{JetLook, build_jet_mesh};
use ngc_models_air::sr71model::{Sr71Look, build_sr71_model};
use ngc_models_air::tomcatmodel::{TomcatLook, build_tomcat_model};
use ngc_world::airbase;
use std::time::Instant;

/// How far the model's lowest point is below its origin (m): what puts the wheels on the ground.
pub fn lowest(model: &mut Model) -> f64 {
    let root = model.root;
    model.graph.update_matrix_world(root, true);
    let mut low = f64::INFINITY;
    for o in model.graph.subtree(root) {
        // only what is drawn: hidden parts (a stowed hook, the far LOD shells) do not stand on the ramp
        let mut seen = true;
        let mut at = Some(o);
        while let Some(p) = at {
            seen &= model.graph[p].visible;
            at = model.graph[p].parent();
        }
        let (Some(part), true) = (model.scene.meshes.get(&o), seen) else { continue };
        let mw = model.graph[o].matrix_world;
        let pos = part.geometry.position();
        for i in 0..pos.count() {
            low = low.min(pos.vec3(i).apply_matrix4(&mw).y);
        }
    }
    if low.is_finite() { low } else { 0.0 }
}

pub fn spawn_flightline(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ModelMaterial>,
    images: &mut Assets<Image>,
    draw: &Draw2d,
) {
    let t = Instant::now();
    let ab = airbase();
    let mut tomcat = build_tomcat_model(107);
    tomcat.animate(&TomcatLook { on_ground: true, ..TomcatLook::default() }, 0.0, 0.0, false);
    let mut hornet = build_jet_mesh(1, Some(0));
    hornet.animate(&JetLook::default(), 0.0, 0.0, false);
    let mut herc = build_c130_mesh(&CREW_HEADS);
    herc.animate(&C130Look::default(), 0.0, 0.0, false);
    let mut blackbird = build_sr71_model("17972");
    blackbird.animate(&Sr71Look::default(), 0.0, 0.0, false);
    // their markings (insignia, lettering, modex): each model's canvases, drawn as the JS draws them
    let marks = Instant::now();
    let pictures = draw.textures(&tomcat.canvas_names(), |n, m| tomcat.draw_canvas(n, m));
    tomcat.model.textures.extend(pictures);
    let pictures = draw.textures(&hornet.canvas_names(), |n, m| hornet.draw_canvas(n, m));
    hornet.model.textures.extend(pictures);
    let pictures = draw.textures(&herc.canvas_names(), |n, m| herc.draw_canvas(n, m));
    herc.model.textures.extend(pictures);
    let pictures = draw.textures(&blackbird.canvas_names(), |n, m| blackbird.draw_canvas(n, m));
    blackbird.model.textures.extend(pictures);
    let marks_ms = marks.elapsed().as_secs_f64() * 1e3;

    // the base's four ramp spots, in front of the hangars; the two fighters between them
    let (c130, sr71) = (ab.spot("c130", true).expect("slot"), ab.spot("sr71", true).expect("slot"));
    let (c130b, sr71b) = (ab.spot("c130b", true).expect("slot"), ab.spot("sr71b", true).expect("slot"));
    let mut total = 0;
    for (name, model, spot) in [
        ("KC-130R", &mut herc.model, c130),
        ("F-14A", &mut tomcat.model, c130b),
        ("SR-71A", &mut blackbird.model, sr71),
        ("F/A-18A", &mut hornet.model, sr71b),
    ] {
        let lift = -lowest(model);
        let at = Transform::from_xyz(spot.x as f32, (spot.y + lift) as f32, spot.z as f32)
            .with_rotation(Quat::from_rotation_y(spot.yaw as f32));
        let s = spawn_model(commands, meshes, materials, images, model, at);
        total += s.triangles;
        info!(
            "flight line: {name} at x {:.0}, z {:.0}, ramp {:.1} m: {} objects, {} mesh parts, {} triangles, origin {:.2} m above the ramp",
            spot.x,
            spot.z,
            spot.y,
            s.by_obj.len(),
            s.meshes,
            s.triangles,
            lift
        );
    }
    info!(
        "flight line: 4 aircraft, {total} triangles, built in {:.0} ms (of it their markings {marks_ms:.0} ms)",
        t.elapsed().as_secs_f64() * 1e3
    );
}
