//! Ground clutter round the camera: grass tufts, maquis bushes, rocks and stones (renderkit/nature.js
//! `createClutter`) as the native program draws them.
//!
//! Ported and tested elsewhere: what grows in an 8 m cell (`ngc_models_world::natureplace::gen_cell`, 34 candidates
//! a cell, each asking the host what the ground is there), the four meshes (`nature::clutter_geos`), the host's
//! answer (`ngc_world::naturehost::NatureHost::clutter_sample`: main.js's `sample`, with its open-ground rule that
//! keeps clutter off roads, pads, bases, crop fields and every building's footprint).
//!
//! **Departures from the JS, each because the engine does the job itself:** the JS refills four instance sets from
//! its cached cells whenever the camera crosses a cell or turns, picking the cells inside the view cone. Here a
//! cell's instances are entities, spawned when the cell comes into reach and despawned when it is well out of it;
//! the engine culls by its own frustum. The shrink into the ground with distance is the JS's (in `nature.wgsl`'s
//! vertex stage). The tier's density is applied when a cell is spawned (the JS applies it at every refill).
//! - The grass takes the ground's grass colour: from look step 9 the splatted ground's mean at the tuft's own place
//!   (nature.wgsl `ground_grass_mean`, the JS's `rtGrassMean` with terrain.wgsl's colours), below it one colour.
//! - The grass and the stones cast no shadow (the JS's bushes and rocks do). The scanned rocks and bushes (flora.rs)
//!   do: the shrink is measured from the camera's place in the shadow passes too (nature.wgsl `clutter_eye`: the
//!   view's LOD origin, which for a sun's cascade is the camera's place).

use crate::flora::{Flora, Kind};
use crate::huey::Ground;
use crate::nature::{self, NatureAtlas, NatureMaterial};
use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_models_world::nature::{NatureTier, cl, clutter_geos, nature_tier};
use ngc_models_world::natureplace::{CELL, Sample, gen_cell};
use ngc_models_world::natureshader::fract;
use ngc_war::SimZone;
use ngc_war::landinghard::on_hard;
use ngc_war::zone::exact_on;
use ngc_world::ISLANDS;
use ngc_world::damage::Damage;
use ngc_world::layout::ZonePiece;
use ngc_world::naturehost::{KeepBase, KeepPad, NatureGround, NatureHost, ZoneKeep};
use ngc_world::net::Net;
use ngc_world::solid::{SPart, Solid};

/// The zone's pieces, handed from the world's builder to [`init`] (the world solid is built from them).
#[derive(Resource)]
pub struct Seed {
    pub pieces: Vec<ZonePiece>,
}

/// The clutter's state. It lives on the main thread (the world solid holds a ground function that is not `Send`).
pub struct ClutterField {
    meshes: [Handle<Mesh>; 4],
    materials: [Handle<NatureMaterial>; 4],
    /// the cells that are spawned, by their indices (x / 8 m, z / 8 m)
    cells: HashMap<(i64, i64), (Vec<Entity>, [usize; 4])>,
    nat: NatureHost,
    solid: Solid,
    dmg: Damage,
    tier: NatureTier,
    /// instances on screen, for the report
    pub instances: usize,
    /// look step 12: the near grass (below), its cells and its material (the tuft's, shrinking within [`NEAR_R`])
    near_on: bool,
    near_cells: HashMap<(i64, i64), Vec<Entity>>,
    near_material: Handle<NatureMaterial>,
    pub near_instances: usize,
    /// the photoscanned bushes, rocks and stones (flora.rs; none with `NGC_FLORA=0`): kinds 1, 2, 3
    flora: Option<Flora>,
    /// the grass tufts of photographed cards (trees.rs `Grass`; not with `NGC_GRASS=0` or `NGC_TREES=0`: then the JS's
    /// tuft), chosen by the instance's seed
    tufts: Vec<Handle<Mesh>>,
    /// the clutter's bushes as the island's card scrub (trees.rs; app-flora3): its three levels and the clutter's
    /// material for it. The first pass's needle scan turned into the JS's crown at 40 m, a change one could see.
    card_bush: Option<([Handle<Mesh>; 3], Handle<NatureMaterial>)>,
    /// instances by kind (tuft, bush, rock, stone), for the report
    pub kinds: [usize; 4],
    /// for the report: the nearest instance of each kind to the eye when its cell was spawned (distance, x y z scale)
    nearest: [Option<(f32, [f32; 4])>; 4],
    /// the eye's place on the frame before (cells are fetched ahead along its motion)
    last_eye: Option<Vec3>,
    /// for the report: cells generated, the most in one frame, and the longest frame's generation (ms)
    pub built: (usize, usize, f32),
}

/// **The near grass (look step 12, a native addition).** The JS's clutter is 34 candidates to an 8 m cell: at the
/// most one tuft to two square metres, which from a man's height is a lawn with a plant here and there. Within
/// this many metres of the eye the ground gets short grass as well: the same tuft at a quarter to a half of its
/// size, [`NEAR_PER_CELL`] candidates to a [`NEAR_CELL`] m cell (five to the square metre), on grass only, asked
/// of the same host (so none on roads, pads, crops or in a house) and shrinking into the ground towards the ring's
/// edge by the JS's own rule.
const NEAR_R: f64 = 26.0;
const NEAR_CELL: f64 = 4.0;
const NEAR_PER_CELL: usize = 80;
/// Near cells generated in one frame (80 questions to the host each).
const NEAR_CELLS_A_FRAME: usize = 6;

impl ClutterField {
    /// For the report of a `--shot` run.
    pub fn summary(&self) -> String {
        format!(
            "clutter: {} instances in {} cells of {CELL} m (tufts, bushes, rocks, stones: {:?}, {}); near grass: {} tufts in {} cells of {NEAR_CELL} m; cells built {}, at most {} in a frame, the longest frame's building {:.2} ms\n",
            self.instances,
            self.cells.len(),
            self.kinds,
            if self.flora.is_some() { "the bushes, rocks and stones scanned (flora.rs)" } else { "the JS's meshes" },
            self.near_instances,
            self.near_cells.len(),
            self.built.0,
            self.built.1,
            self.built.2
        ) + &format!(
            "clutter: the nearest bush, rock, stone to the eye (distance, x y z scale): {:?}\n",
            &self.nearest[1..]
        )
    }
}

/// main.js's ground and world as the clutter's `sample` asks for them.
struct Host<'a> {
    zone: &'a mut SimZone,
    solid: &'a mut Solid,
    dmg: &'a Damage,
}

impl NatureGround for Host<'_> {
    fn terrain_h(&mut self, x: f64, z: f64) -> f64 {
        self.zone.exact(x, z)
    }
    fn cleared_at(&mut self, x: f64, z: f64) -> bool {
        self.zone.net.cleared_at(x, z)
    }
    fn clearing_at(&mut self, x: f64, z: f64) -> bool {
        self.zone.net.clearing_at(x, z).is_some()
    }
    fn on_hard(&mut self, x: f64, z: f64, m: f64) -> bool {
        on_hard(&self.zone.hards, x, z, m).is_some()
    }
    fn solid_near(&mut self, x: f64, z: f64, r: f64) -> Vec<SPart> {
        self.solid.near(&mut self.zone.net, self.dmg, &mut |n: &mut Net, x, z| n.island_h(x, z), x, z, r)
    }
}

/// The rocks' gain: the JS's is 1.5; here that put a stone at (219, 213, 200) beside the island's own rock face at
/// (197, 191, 181) under this exposure: white chips on the grass. 1.1 brings them to the rock they come from.
pub const GAIN_ROCK: f32 = 1.1;
/// The bushes' gain (the JS's).
pub const GAIN_BUSH: f32 = 1.4;

/// Builds the clutter's meshes, materials, host and world solid. Runs once, after the world is spawned.
pub fn init(world: &mut World) {
    let Some(seed) = world.remove_resource::<Seed>() else { return };
    let Some(atlas) = world.get_resource::<NatureAtlas>().map(|a| a.0.clone()) else { return };
    let (keep, bases, pads, hards) = {
        let ground = world.resource::<Ground>();
        let zone = ground.0.lock().expect("ground");
        let keep = ZoneKeep {
            pads: zone.pads.iter().map(|p| KeepPad { x: p.x, z: p.z, r: p.r, cave: ISLANDS[p.isl].cave() }).collect(),
            bases: zone.bases.iter().map(|b| KeepBase { x: b.x, z: b.z }).collect(),
        };
        (keep, zone.bases.clone(), zone.pads.clone(), zone.hards.clone())
    };
    // main.js: createWorldSolid({ zone: the zone's pieces, zoneHf: terrainH })
    let solid = Solid::new(
        Some(seed.pieces),
        Some(Box::new(move |n: &mut Net, x: f64, z: f64| exact_on(n, &bases, &pads, &hards, x, z))),
    );
    let tier = nature_tier("high").expect("the high tier");
    let geos = clutter_geos();
    let meshes: [Handle<Mesh>; 4] = {
        let mut store = world.resource_mut::<Assets<Mesh>>();
        std::array::from_fn(|i| store.add(nature::mesh_from(&geos[i].geometry()).0))
    };
    // tuft, bush, rock, stone: the gains of createClutter's materials; all shrink within the tier's radius; the
    // grass takes the ground's grass colour (ground.rs's class colour for grass)
    let r = tier.clutter_r as f32;
    // (w: from look step 9 the ground is splatted and the tufts take its grass colour at their own place)
    let splatted = crate::look::ground_sets().params.p0.x;
    let grass = Vec4::new(0.10, 0.19, 0.05, splatted);
    // the grass of photographed cards (trees.rs): its tufts, and its atlas for the tufts' materials
    let card_grass = world.get_resource::<crate::trees::CardTrees>().and_then(|c| c.grass.clone());
    let card_bush = world
        .get_resource::<crate::trees::CardTrees>()
        .map(|c| (c.scrub.lods.clone(), c.scrub_clutter.clone()))
        .filter(|_| crate::flora::enabled());
    let grass_atlas = card_grass.as_ref().map_or(atlas.clone(), |g| g.atlas.clone());
    let materials: [Handle<NatureMaterial>; 4] = {
        let mut store = world.resource_mut::<Assets<NatureMaterial>>();
        let mut add = |gain: f32, is_grass: f32| {
            let a = if is_grass > 0.5 { grass_atlas.clone() } else { atlas.clone() };
            store.add(nature::material(a, Vec4::new(gain, 1.0, r, is_grass), grass))
        };
        let rock = add(GAIN_ROCK, 0.0);
        [add(1.9, 1.0), add(GAIN_BUSH, 0.0), rock.clone(), rock]
    };
    let near_material = world.resource_mut::<Assets<NatureMaterial>>().add(nature::material(
        grass_atlas.clone(),
        Vec4::new(1.9, 1.0, NEAR_R as f32, 1.0),
        grass,
    ));
    let near_on = world.resource::<crate::Args>().look >= 12;
    let flora = world.get_resource::<Flora>().cloned();
    world.insert_non_send(ClutterField {
        meshes,
        materials,
        cells: HashMap::default(),
        nat: NatureHost::new(keep),
        solid,
        dmg: Damage::new(),
        tier,
        instances: 0,
        near_on,
        near_cells: HashMap::default(),
        near_material,
        near_instances: 0,
        flora,
        tufts: card_grass.map(|g| g.tufts).unwrap_or_default(),
        card_bush,
        kinds: [0; 4],
        nearest: [None; 4],
        last_eye: None,
        built: (0, 0, 0.0),
    });
    info!("clutter: ready (cells of {CELL} m within {} m of the eye)", tier.clutter_r);
}

/// The most cells generated in one frame (a cell asks the host 34 times and spawns about 30 entities).
const CELLS_A_FRAME: usize = 32;
/// The time the cells of one frame may take (ms): past it the rest wait for the next frame (app-flora3: they are
/// fetched ahead of the eye, so a cell waits out of sight).
const BUILD_MS: f32 = 1.2;
/// How far ahead along the eye's motion cells are fetched: this many frames of the present motion (at 60 a second,
/// about 0.7 s: at 50 m/s 35 m), so that no cell is built on the frame it comes into reach.
const LEAD_FRAMES: f32 = 40.0;
/// The cells fetched ahead built in one frame, at most.
const AHEAD_A_FRAME: usize = 6;

/// Brings the cells within reach of the camera into being, nearest first, and lets go of those well out of it.
pub fn update(
    cam: Single<&Transform, crate::MainCam>,
    ground: Res<Ground>,
    field: Option<NonSendMut<ClutterField>>,
    mut commands: Commands,
) {
    let Some(mut field) = field else { return };
    let ClutterField {
        meshes,
        materials,
        cells,
        nat,
        solid,
        dmg,
        tier,
        instances,
        near_on,
        near_cells,
        near_material,
        near_instances,
        flora,
        tufts,
        kinds,
        nearest,
        last_eye,
        built,
        card_bush,
    } = &mut *field;
    // a tuft's mesh: one of the photographed ones by its seed, else the JS's
    let tuft_of = |seed: f64| -> Handle<Mesh> {
        if tufts.is_empty() {
            meshes[0].clone()
        } else {
            tufts[((fract(seed * 5.37 + 0.11) * tufts.len() as f64) as usize).min(tufts.len() - 1)].clone()
        }
    };
    let Ok(mut zone) = ground.0.lock() else { return };
    let t0 = std::time::Instant::now();
    // createClutter update(): how far the ring reaches on the ground from this height. (Native: the height is taken
    // above the terrain. The JS takes it above its clutter sample, which is nothing over a road, a pad or a house:
    // there the eye counted as high above the sea, the ring shrank and its cells were let go, and they came back
    // whole when the eye was over grass again.)
    let p = cam.translation;
    let (px, py, pz) = (p.x as f64, p.y as f64, p.z as f64);
    let ground_y = |zone: &mut SimZone, x: f64, z: f64| zone.exact(x, z).max(0.0);
    let rr = tier.clutter_r;
    let reach_at = |above: f64| if above < rr { (rr * rr - above * above).sqrt() } else { 0.0 };
    let above = (py - ground_y(&mut zone, px, pz)).max(0.0);
    let reach = reach_at(above);
    // where the eye will be in a moment (its motion over the last frame, LEAD_FRAMES on): cells within reach of
    // that place are fetched too, while they are still out of sight
    let step = last_eye.map_or(Vec3::ZERO, |l| p - l);
    *last_eye = Some(p);
    let step = if step.length() > 30.0 { Vec3::ZERO } else { step };
    let ahead = p + step * LEAD_FRAMES;
    let (ax, ay, az) = (ahead.x as f64, ahead.y as f64, ahead.z as f64);
    let reach_ahead = reach_at((ay - ground_y(&mut zone, ax, az)).max(0.0));
    let mut host = Host { zone: &mut zone, solid, dmg };
    let mut sample =
        |x: f64, z: f64| nat.clutter_sample(&mut host, x, z, None).map(|q| Sample { y: q.y, s: q.s, rock: q.rock });
    let (ci, cj) = ((px / CELL).floor() as i64, (pz / CELL).floor() as i64);
    let n = (reach / CELL).ceil() as i64 + 1;
    let dist2 = |i: i64, j: i64| {
        let (x, z) = ((i as f64 + 0.5) * CELL - px, (j as f64 + 0.5) * CELL - pz);
        x * x + z * z
    };
    let dist2_ahead = |i: i64, j: i64| {
        let (x, z) = ((i as f64 + 0.5) * CELL - ax, (j as f64 + 0.5) * CELL - az);
        x * x + z * z
    };

    // let go of the cells well out of reach of the eye and of where it is going (a margin of three cells, so a hover
    // at the edge does not thrash)
    let far = (reach + 3.0 * CELL) * (reach + 3.0 * CELL);
    let far_ahead = (reach_ahead + 3.0 * CELL) * (reach_ahead + 3.0 * CELL);
    let gone: Vec<(i64, i64)> = cells
        .keys()
        .copied()
        .filter(|&(i, j)| (reach <= 0.0 || dist2(i, j) > far) && (reach_ahead <= 0.0 || dist2_ahead(i, j) > far_ahead))
        .collect();
    for k in gone {
        if let Some((es, n)) = cells.remove(&k) {
            *instances -= n[0] + n[1] + n[2] + n[3];
            for (a, b) in kinds.iter_mut().zip(n) {
                *a -= b;
            }
            for e in es {
                commands.entity(e).despawn();
            }
        }
    }
    // (from above the ring's height nothing is in reach: nothing is generated, and the near grass below lets go)
    let grow = reach > 0.0 || reach_ahead > 0.0;

    // the cells within reach that are not there yet, nearest first (those in reach now before those fetched ahead),
    // a few a frame
    let near = (reach + CELL) * (reach + CELL);
    let near_ahead = (reach_ahead + CELL) * (reach_ahead + CELL);
    let mut wanted: Vec<(i64, i64)> = Vec::new();
    let (ai, aj) = ((ax / CELL).floor() as i64, (az / CELL).floor() as i64);
    let na = (reach_ahead / CELL).ceil() as i64 + 1;
    for (oi, oj, m) in [(ci, cj, n), (ai, aj, na)] {
        for dj in -m..=m {
            for di in -m..=m {
                let (i, j) = (oi + di, oj + dj);
                let want =
                    (reach > 0.0 && dist2(i, j) <= near) || (reach_ahead > 0.0 && dist2_ahead(i, j) <= near_ahead);
                if want && !cells.contains_key(&(i, j)) && !wanted.contains(&(i, j)) {
                    wanted.push((i, j));
                }
            }
        }
    }
    // (a cell fetched ahead counts as twice as far: the ones in reach now come first)
    let order = |i: i64, j: i64| if dist2(i, j) <= near { dist2(i, j) } else { 4.0 * dist2(i, j) };
    wanted.sort_by(|a, b| order(a.0, a.1).total_cmp(&order(b.0, b.1)));
    let dens = [tier.grass, tier.bush, tier.rocks, tier.rocks];
    let mut made = 0;
    let mut ahead_made = 0;
    for &(i, j) in wanted.iter().take(if grow { CELLS_A_FRAME } else { 0 }) {
        if made > 0 && t0.elapsed().as_secs_f32() * 1e3 > BUILD_MS {
            break;
        }
        // (the cells fetched ahead, out of reach still, a few a frame: spawning their entities costs more than their
        // building, which BUILD_MS measures; when the eye went from still to 50 m/s at once, 30 of them in a frame
        // made three frames of 11 ms)
        if dist2(i, j) > near {
            if ahead_made >= AHEAD_A_FRAME {
                break;
            }
            ahead_made += 1;
        }
        made += 1;
        let cell = gen_cell(i as f64, j as f64, &mut sample);
        let mut es = Vec::new();
        let mut n = [0usize; 4];
        for (ti, a) in cell.t.iter().enumerate() {
            for rec in a.as_chunks::<11>().0 {
                // the tier's density: by the instance's rank (the rarer survive farther, and at a lower tier)
                if fract(rec[7] as f64 * 7.31) >= dens[ti] {
                    continue;
                }
                let (transform, tag) = nature::instance(&rec[..8], &rec[8..11]);
                n[ti] += 1;
                let d = ((rec[0] as f64 - px).hypot(rec[2] as f64 - pz)) as f32;
                if nearest[ti].is_none_or(|(e, _)| d < e) {
                    nearest[ti] = Some((d, [rec[0], rec[1], rec[2], rec[3]]));
                }
                // a bush: the island's card scrub at its own levels (those of nature.rs `card_ranges` for the scrub)
                if ti == 1
                    && let Some((lods, material)) = card_bush.as_ref()
                {
                    let (a, b) = (36.75..49.0, 98.0..122.5);
                    let ranges = [
                        VisibilityRange { start_margin: 0.0..0.0, end_margin: a.clone(), use_aabb: false },
                        VisibilityRange { start_margin: a, end_margin: b.clone(), use_aabb: false },
                        VisibilityRange { start_margin: b, end_margin: 1.0e6..1.0e6, use_aabb: false },
                    ];
                    for (l, range) in ranges.into_iter().enumerate() {
                        es.push(
                            commands
                                .spawn((
                                    Mesh3d(lods[l].clone()),
                                    MeshMaterial3d(material.clone()),
                                    transform,
                                    tag.clone(),
                                    range,
                                ))
                                .id(),
                        );
                    }
                    continue;
                }
                // a scanned shape at its levels of detail (flora.rs), chosen by the instance's seed
                let kind = [None, Some(Kind::Bush), Some(Kind::Rock), Some(Kind::Stone)][ti];
                let scan = kind.zip(flora.as_ref()).and_then(|(k, f)| Flora::pick(f.of(k), rec[7]));
                if let Some(shape) = scan {
                    for (l, mesh) in shape.lods.iter().enumerate() {
                        let mut e = commands.spawn((
                            Mesh3d(mesh.clone()),
                            MeshMaterial3d(shape.materials[l].clone()),
                            transform,
                            tag.clone(),
                            shape.ranges[l].clone(),
                        ));
                        if !shape.casts {
                            e.insert(NotShadowCaster);
                        }
                        es.push(e.id());
                    }
                    continue;
                }
                es.push(
                    commands
                        .spawn((
                            Mesh3d(if ti == 0 { tuft_of(rec[7] as f64) } else { meshes[ti].clone() }),
                            MeshMaterial3d(materials[ti].clone()),
                            transform,
                            tag,
                            NotShadowCaster,
                        ))
                        .id(),
                );
            }
        }
        *instances += n[0] + n[1] + n[2] + n[3];
        for (a, b) in kinds.iter_mut().zip(n) {
            *a += b;
        }
        cells.insert((i, j), (es, n));
    }

    // ---- the near grass: the same in a smaller ring of smaller cells
    if !*near_on {
        note_built(built, made, t0);
        return;
    }
    // (native: the near grass's ring is taken in three dimensions, as its shrink is: from more than NEAR_R above the
    // ground nothing of it could show, and none is built)
    let near_reach = if above < NEAR_R { (NEAR_R * NEAR_R - above * above).sqrt() } else { 0.0 };
    let ndist2 = |i: i64, j: i64| {
        let (x, z) = ((i as f64 + 0.5) * NEAR_CELL - px, (j as f64 + 0.5) * NEAR_CELL - pz);
        x * x + z * z
    };
    let nfar = (near_reach + 2.0 * NEAR_CELL) * (near_reach + 2.0 * NEAR_CELL);
    let gone: Vec<(i64, i64)> =
        near_cells.keys().copied().filter(|&(i, j)| near_reach <= 0.0 || ndist2(i, j) > nfar).collect();
    for k in gone {
        if let Some(es) = near_cells.remove(&k) {
            *near_instances -= es.len();
            for e in es {
                commands.entity(e).despawn();
            }
        }
    }
    if near_reach <= 0.0 {
        note_built(built, made, t0);
        return;
    }
    let (ni, nj) = ((px / NEAR_CELL).floor() as i64, (pz / NEAR_CELL).floor() as i64);
    let nn = (near_reach / NEAR_CELL).ceil() as i64 + 1;
    let nnear = (near_reach + NEAR_CELL) * (near_reach + NEAR_CELL);
    let mut wanted: Vec<(i64, i64)> = Vec::new();
    for dj in -nn..=nn {
        for di in -nn..=nn {
            let (i, j) = (ni + di, nj + dj);
            if ndist2(i, j) <= nnear && !near_cells.contains_key(&(i, j)) {
                wanted.push((i, j));
            }
        }
    }
    wanted.sort_by(|a, b| ndist2(a.0, a.1).total_cmp(&ndist2(b.0, b.1)));
    for &(i, j) in wanted.iter().take(NEAR_CELLS_A_FRAME) {
        if made > 0 && t0.elapsed().as_secs_f32() * 1e3 > BUILD_MS {
            break;
        }
        made += 1;
        // the JS clutter's own hash, on this grid's cell (offset so that the two grids do not repeat each other)
        let h = |a: f64, b: f64| {
            fract(((i as f64 * 127.1 + j as f64 * 311.7) + a * 74.7 + b * 13.13 + 91.7).sin() * 43758.5453)
        };
        let mut es = Vec::new();
        for k in 0..NEAR_PER_CELL {
            let k = k as f64;
            let (x, z) = ((i as f64 + h(k, 1.0)) * NEAR_CELL, (j as f64 + h(k, 2.0)) * NEAR_CELL);
            let Some(q) = sample(x, z) else { continue };
            if q.s != cl::GRASS {
                continue;
            }
            let (w, seed) = (h(k, 4.0), h(k, 5.0));
            // a fifth of them dry, as the JS's tufts (its STRAW tint, half as strong)
            let dry = if w < 0.2 { 0.3 } else { 0.0 };
            let c = [1.0 + 0.35 * dry, 1.0 + 0.12 * dry, 1.0 - 0.5 * dry];
            let (a, b) = (seed * 6.283, fract(seed * 17.3) * 6.283);
            let tilt = 0.15 * fract(seed * 5.1);
            let rec = [
                x as f32,
                (q.y - 0.02) as f32,
                z as f32,
                (0.22 + 0.25 * h(k, 3.0)) as f32,
                a as f32,
                (b.cos() * tilt) as f32,
                (b.sin() * tilt) as f32,
                seed as f32,
            ];
            let (transform, tag) = nature::instance(&rec, &[c[0] as f32, c[1] as f32, c[2] as f32]);
            es.push(
                commands
                    .spawn((
                        Mesh3d(tuft_of(seed)),
                        MeshMaterial3d(near_material.clone()),
                        transform,
                        tag,
                        NotShadowCaster,
                    ))
                    .id(),
            );
        }
        *near_instances += es.len();
        near_cells.insert((i, j), es);
    }
    note_built(built, made, t0);
}

/// The report's count of the cells built and of the longest frame's building.
fn note_built(built: &mut (usize, usize, f32), made: usize, t0: std::time::Instant) {
    built.0 += made;
    built.1 = built.1.max(made);
    if made > 0 {
        built.2 = built.2.max(t0.elapsed().as_secs_f32() * 1e3);
    }
}
