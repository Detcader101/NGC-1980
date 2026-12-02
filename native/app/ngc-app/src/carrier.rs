//! The ALBATROSS (ngc-models-naval's port of units/naval/albatross.js) at the fleet's starting spot, on a flat sea.
//! She is the model with her own animation (the SPS-48 turning, the deck tug on its lap, the lifts). Without `--war`
//! she stands still; with it she is the war's ship (ngc-sim): war.rs hands her place and motion on the sea over
//! (`jetworld::ship_motion`) and [`tick`] puts her hull there.

use crate::canvas::Draw2d;
use crate::crew::{self, CrewDraw, CrewFilter, CrewMaterial};
use crate::model::{ModelMaterial, Spawned, spawn_model, sync};
use bevy::prelude::*;
use ngc_core::three::{Euler, Order, Vector3};
use ngc_infantry::humanfig::HumanFigures;
use ngc_models_air::jetmodel::{JetLook, build_jet_mesh};
use ngc_models_naval::albatross::{AlbOpts, Albatross, build_albatross};
use ngc_models_naval::navkit::{BakeOpts, bake};
use ngc_war::SimZone;
use ngc_world::fleet_start;
use ngc_world::nav::create_nav;
use std::time::Instant;

#[derive(Resource)]
pub struct Carrier {
    ship: Albatross,
    spawned: Spawned,
    /// seconds since she was built (the lamps flash on it)
    t: f64,
    /// her place: x, z, heading
    pub at: [f64; 3],
    /// her deck crew (crew.rs)
    crew: Option<CrewDraw>,
}

impl Carrier {
    /// For the report beside a picture.
    pub fn crew_summary(&self) -> Option<String> {
        self.crew.as_ref().map(CrewDraw::summary)
    }
    /// Her model (the jet's world reads her lifts and the aircraft parked on them: jet.rs).
    pub fn ship(&self) -> &Albatross {
        &self.ship
    }
}

pub fn spawn_carrier(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ModelMaterial>,
    crew_materials: &mut Assets<CrewMaterial>,
    images: &mut Assets<Image>,
    zone: &mut SimZone,
    draw: &Draw2d,
) {
    let t = Instant::now();
    // main.js: carrierStart = seaSpot(...fleetStart(1)), the nearest navigable water to the fleet's start.
    // The game's nav is built on terrainH (islandH plus the landing hards); this one on islandH: the hards are on
    // beaches and do not move a spot in open water.
    let nav = create_nav(&mut |x, z| zone.exact(x, z));
    let s = fleet_start(1);
    let (x, z) = nav.nearest_water(s[0], s[1]);
    let nav_ms = t.elapsed().as_secs_f64() * 1e3;

    // albatross.js hornetGeo(): the F/A-18A with its gear down, baked into one vertex-coloured geometry
    let t = Instant::now();
    let mut jet = build_jet_mesh(1, None);
    jet.animate(
        &JetLook { gear: 1.0, hook: 0.0, canopy: 0.0, flap: 0.0, lights: false, ..JetLook::default() },
        0.0,
        0.0,
        false,
    );
    let root = jet.model.root;
    let hornet = bake(&mut jet.model, root, &BakeOpts::default());
    let mut ship = build_albatross(1, AlbOpts { tomcat: true, crew: true, hornet: Some(hornet) });
    // her deck crew: ngc-infantry's people put into the model's crew group (crew.rs draws them)
    let people = Instant::now();
    let deck_crew = crew::attach(&mut ship, &mut HumanFigures::new());
    let people_ms = people.elapsed().as_secs_f64() * 1e3;
    // her paint: the flight deck's markings and the decal sheet, drawn as albatross.js draws them
    let paint = Instant::now();
    let pictures = draw.textures(&ship.canvas_names(), |n, m| ship.draw_canvas(n, m));
    let painted = pictures.len();
    ship.model.textures.extend(pictures);
    let paint_ms = paint.elapsed().as_secs_f64() * 1e3;
    let root = ship.model.root;
    ship.model.graph[root].position = Vector3::new(x, 0.0, z);
    ship.model.graph[root].set_rotation(Euler::new(0.0, s[2], 0.0, Order::XYZ));
    // her place is in the model's own root (as the war moves her); the entity above it stays at the origin
    let spawned = spawn_model(commands, meshes, materials, images, &ship.model, Transform::default());
    let crew = deck_crew.map(|c| crew::spawn(commands, meshes, crew_materials, &ship.model, &spawned, c));
    if let Some(c) = &crew {
        info!("carrier crew: {} people built in {people_ms:.0} ms", c.crew.members.len());
    }
    info!(
        "carrier: ALBATROSS at x {x:.0}, z {z:.0}, heading {:.0} deg: {} objects, {} mesh parts, {} triangles, built in {:.0} ms (of it {painted} canvas textures {paint_ms:.0} ms; sea lanes {nav_ms:.0} ms)",
        s[2].to_degrees(),
        spawned.by_obj.len(),
        spawned.meshes,
        spawned.triangles,
        t.elapsed().as_secs_f64() * 1e3
    );
    commands.insert_resource(Carrier { ship, spawned, t: 0.0, at: [x, z, s[2]], crew });
}

/// albatross.js `parts.tick(dt, t, dist)` each frame, then the entities follow the model.
pub fn tick(
    time: Res<Time>,
    carrier: Option<ResMut<Carrier>>,
    cam: Single<&Transform, crate::MainCam>,
    mut objects: Query<(&mut Transform, &mut Visibility), (Without<Mesh3d>, Without<Camera3d>)>,
    mut parts: Query<(&mut MeshMaterial3d<ModelMaterial>, &mut Visibility), With<Mesh3d>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    mut people: Query<(&mut Transform, &mut Visibility), CrewFilter>,
    mut crew_materials: ResMut<Assets<CrewMaterial>>,
) {
    let Some(mut carrier) = carrier else { return };
    let c = &mut *carrier;
    let dt = time.delta_secs_f64().clamp(1e-3, 0.1);
    c.t += dt;
    // with `--war` she sails: the war's ship (war.rs) places her hull on the moving sea ('YXZ': pitch, heading, roll)
    if let Some(m) = crate::jetworld::ship_motion() {
        let root = c.ship.model.root;
        c.ship.model.graph[root].position = Vector3::new(m.x, m.y + m.heave, m.z);
        c.ship.model.graph[root].set_rotation(Euler::new(m.pitch, m.yaw, m.roll, Order::YXZ));
        c.at = [m.x, m.z, m.yaw];
    }
    let (dx, dz) = (cam.translation.x as f64 - c.at[0], cam.translation.z as f64 - c.at[1]);
    c.ship.tick(dt, c.t, (dx * dx + dz * dz).sqrt());
    if let Some(crew) = &mut c.crew {
        crew::step(crew, &mut c.ship, dt, c.t, cam.translation, &mut people, &mut crew_materials);
    }
    sync(&c.ship.model, &mut c.spawned, &mut objects, &mut parts, &mut materials);
}
