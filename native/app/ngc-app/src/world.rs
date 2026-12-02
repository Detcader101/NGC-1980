//! The built world in the viewer: the control zone's roads, lots, houses and props (chunkgen.js `buildGeo` per zone
//! piece) and the air base (airbasemesh.js), from ngc-models-world, drawn through the model adapter.
//!
//! First wiring: everything is built once at start and shown at its nearest level of detail. Not here yet: the
//! streamed chunks outside the zone, the faction structures on the islands (they must be built in the game's order),
//! trees (the instances are computed, their models are not drawn), power wires (line segments), ruins, the far
//! bands and the choice of band by distance, the fog of war.

use crate::model::{ModelMaterial, spawn_model};
use bevy::prelude::*;
use ngc_models_world::airbasemesh::build_airbase;
use ngc_models_world::chunkgen::{Opts, build_geo, zone_content};
use ngc_war::SimZone;
use ngc_war::zone::exact_on;
use ngc_world::airbase;
use ngc_world::net::Net;
use std::time::Instant;

#[derive(Resource, Default, Clone)]
pub struct WorldStats {
    pub pieces: usize,
    pub meshes: usize,
    pub triangles: usize,
    pub build_ms: f64,
    /// each zone piece's village, garden and hedgerow trees (`ChunkGeo::vtrees` x y z scale, and their species):
    /// the forest draws them (nature.rs)
    pub village_trees: Vec<(Vec<f32>, Vec<u8>)>,
    /// the zone's pieces themselves: the clutter's host builds the world solid from them (clutter.rs)
    pub zone_pieces: Vec<ngc_world::layout::ZonePiece>,
}

pub fn spawn_world(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ModelMaterial>,
    images: &mut Assets<Image>,
    zone: &mut SimZone,
) -> WorldStats {
    let t = Instant::now();
    let mut stats = WorldStats::default();
    // main.js hands the world's generators its own ground (terrainH), asked through the lived-in world they hold
    let SimZone { net, bases, pads, hards, .. } = zone;
    let (bases, pads, hards) = (&*bases, &*pads, &*hards);
    let pieces = net.zone_items(&|n: &mut Net, x, z| exact_on(n, bases, pads, hards, x, z));
    let opts = Opts { nature: false, nat_trees: true, arch: true, lat: 2.5 };
    // (the houses' doors and sills at a man's scale: the native refit, on this thread, which builds them)
    ngc_models_world::arch::set_scale_refit(crate::model::native_models());
    for piece in &pieces {
        let mut content = zone_content(net, piece);
        let geo = build_geo(net, &mut content, &mut |n: &mut Net, x, z| exact_on(n, bases, pads, hards, x, z), &opts);
        if let (Some(d), Some(k)) = (&geo.vtrees, &geo.vkinds) {
            stats.village_trees.push((d.clone(), k.clone()));
        }
        let mut model = geo.to_model(true);
        // the far bands are the same things seen from a distance: hidden until bands are chosen by distance
        for o in model.graph.subtree(model.root) {
            if matches!(model.graph[o].name.as_str(), "sF" | "gF") {
                model.graph[o].visible = false;
            }
        }
        let s = spawn_model(commands, meshes, materials, images, &model, Transform::default());
        stats.pieces += 1;
        stats.meshes += s.meshes;
        stats.triangles += s.triangles;
    }
    stats.zone_pieces = pieces;
    let ab = build_airbase(airbase()).to_model();
    let s = spawn_model(commands, meshes, materials, images, &ab, Transform::default());
    stats.meshes += s.meshes;
    stats.triangles += s.triangles;
    stats.build_ms = t.elapsed().as_secs_f64() * 1e3;
    info!(
        "world: {} zone pieces + the air base, {} mesh parts, {} triangles (all bands), built in {:.0} ms",
        stats.pieces, stats.meshes, stats.triangles, stats.build_ms
    );
    stats
}
