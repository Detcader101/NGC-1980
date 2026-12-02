//! The ground as the viewer draws it for now: `islandH` (ngc-world: the terrain with roads, lots and pads cut in)
//! sampled on two grids and coloured per vertex. The natural ground is the world's profile (`--terrain`: the JS's
//! source ground, or the native generator's; `SimZone::exact` and the surface grid both follow it). Inside the control zone the zone's own 2.5 m grid; outside, a coarse
//! grid over the wild land so the air base and the far shore exist. No level of detail and no materials yet: this is
//! the port's data on screen, not the game's look.

use crate::look::{MAX_PADS, PadData, TerrainMaterial, TerrainSurface};
use bevy::{asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology};
use ngc_war::SimZone;
use ngc_world::{SURF_NAMES, ZONE_C, ZONE_E, ZONE_N, airbase};
use std::time::Instant;

/// Grid cells per chunk side.
const CHUNK: usize = 128;
/// The far grid: cell size and half extent (m).
const FAR_C: f64 = 20.0;
const FAR_E: f64 = 12000.0;

#[derive(Resource, Default, Clone)]
pub struct SceneStats {
    pub bake_ms: f64,
    pub height_ms: f64,
    pub mesh_ms: f64,
    pub chunks: usize,
    pub verts: usize,
    pub tris: usize,
    pub road_cells: usize,
    pub roads: usize,
}

/// A regular height grid in the XZ plane with a colour per point.
struct Grid {
    n: usize,
    cell: f32,
    /// World coordinate of point (0, 0).
    origin: f32,
    h: Vec<f32>,
    col: Vec<[f32; 3]>,
    /// What the ground is made of at each point, as main.js's surface map holds it (`SURF_W`): sand, rock, mud, dirt;
    /// grass is what is left of 1. Outside the zone there is no surface map: -1 in the first, and the shader decides
    /// by height and slope (main.js's `wild`).
    w: Vec<[f32; 4]>,
}

impl Grid {
    /// One chunk as a mesh; `skip(i, j)` leaves out the cell whose low corner is (i, j). Normals use the whole grid.
    fn chunk(&self, ci: usize, cj: usize, skip: &dyn Fn(usize, usize) -> bool) -> Option<Mesh> {
        let n = self.n;
        let (i1, j1) = ((ci + CHUNK).min(n - 1), (cj + CHUNK).min(n - 1));
        let (w, d) = (i1 - ci + 1, j1 - cj + 1);
        let mut idx = Vec::with_capacity((w - 1) * (d - 1) * 6);
        for j in 0..d - 1 {
            for i in 0..w - 1 {
                if skip(ci + i, cj + j) {
                    continue;
                }
                let (k00, k10) = ((j * w + i) as u32, (j * w + i + 1) as u32);
                let (k01, k11) = (((j + 1) * w + i) as u32, ((j + 1) * w + i + 1) as u32);
                idx.extend_from_slice(&[k00, k01, k10, k10, k01, k11]);
            }
        }
        if idx.is_empty() {
            return None;
        }
        let (mut pos, mut nor, mut col) =
            (Vec::with_capacity(w * d), Vec::with_capacity(w * d), Vec::with_capacity(w * d));
        let (mut uv0, mut uv1) = (Vec::with_capacity(w * d), Vec::with_capacity(w * d));
        for j in cj..=j1 {
            for i in ci..=i1 {
                let p = self.point(i, j);
                pos.push(p.pos);
                nor.push(p.nor);
                col.push(p.col);
                uv0.push(p.uv0);
                uv1.push(p.uv1);
            }
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv0);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
        mesh.insert_indices(Indices::U32(idx));
        Some(mesh)
    }
}

// ---- ngc-appgfx BEGIN: one grid point as the chunks carry it, and the zone grid kept for relief.rs's near patch
// (the patch copies this surface exactly and then displaces it: one rule for both, here)
/// One vertex of the ground: position, normal, colour, and the surface weights in the two UV sets.
pub struct GroundPoint {
    pub pos: [f32; 3],
    pub nor: [f32; 3],
    pub col: [f32; 4],
    pub uv0: [f32; 2],
    pub uv1: [f32; 2],
}

impl Grid {
    /// Point (i, j); the normal from the heights on either side (the whole grid's).
    fn point(&self, i: usize, j: usize) -> GroundPoint {
        let n = self.n;
        let k = j * n + i;
        let (il, ir) = (i.saturating_sub(1), (i + 1).min(n - 1));
        let (ju, jd) = (j.saturating_sub(1), (j + 1).min(n - 1));
        let dx = (self.h[j * n + ir] - self.h[j * n + il]) / ((ir - il) as f32 * self.cell);
        let dz = (self.h[jd * n + i] - self.h[ju * n + i]) / ((jd - ju) as f32 * self.cell);
        let c = self.col[k];
        // the surface weights ride in the two UV sets (the ground has no other use for them): terrain.wgsl
        let sw = self.w[k];
        GroundPoint {
            pos: [self.origin + i as f32 * self.cell, self.h[k], self.origin + j as f32 * self.cell],
            nor: Vec3::new(-dx, 1.0, -dz).normalize().to_array(),
            col: [c[0], c[1], c[2], 1.0],
            uv0: [sw[0], sw[1]],
            uv1: [sw[2], sw[3]],
        }
    }
}

static NEAR_GRID: std::sync::OnceLock<Grid> = std::sync::OnceLock::new();

/// The zone grid's point (i, j) (`ZONE_C` apart from `-ZONE_E`), once the ground is spawned; `None` off the grid.
pub fn near_point(i: i64, j: i64) -> Option<GroundPoint> {
    let g = NEAR_GRID.get()?;
    (i >= 0 && j >= 0 && (i as usize) < g.n && (j as usize) < g.n).then(|| g.point(i as usize, j as usize))
}
// ---- ngc-appgfx END

/// Linear-light placeholder colours.
fn surface_colour(name: &str) -> [f32; 3] {
    match name {
        "grass" => [0.10, 0.19, 0.05],
        "sand" => [0.60, 0.52, 0.35],
        "wetsand" => [0.36, 0.31, 0.21],
        "rock" => [0.23, 0.22, 0.20],
        "mud" => [0.17, 0.13, 0.09],
        "dirt" => [0.27, 0.20, 0.12],
        "shingle" | "gravel" => [0.34, 0.33, 0.30],
        "marsh" => [0.12, 0.18, 0.08],
        "asphalt" | "tarmac" => [0.045, 0.045, 0.05],
        "concrete" => [0.42, 0.42, 0.40],
        "cobble" | "stone" | "paved" => [0.26, 0.25, 0.24],
        "timber" | "wood" | "planks" => [0.22, 0.15, 0.09],
        _ => [0.30, 0.10, 0.30], // a surface name this viewer does not know: make it stand out
    }
}

/// main.js `SURF_W`: a surface's weights in the surface map (sand, rock, mud, dirt; shingle is rock .59 + dirt .41,
/// marsh .59 mud; grass is the remainder).
fn surface_weights(name: &str) -> [f32; 4] {
    match name {
        "sand" | "wetsand" => [1.0, 0.0, 0.0, 0.0],
        "rock" => [0.0, 1.0, 0.0, 0.0],
        "mud" => [0.0, 0.0, 1.0, 0.0],
        "dirt" => [0.0, 0.0, 0.0, 1.0],
        "shingle" => [0.0, 150.0 / 255.0, 0.0, 105.0 / 255.0],
        "marsh" => [0.0, 0.0, 150.0 / 255.0, 0.0],
        _ => [0.0; 4],
    }
}

/// The sea bed darkens with depth.
fn under_water(c: [f32; 3], h: f32) -> [f32; 3] {
    let k = if h < 0.0 { (1.0 + h / 8.0).clamp(0.25, 1.0) } else { 1.0 };
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Builds and spawns the ground. Returns what was built and how long it took.
pub fn spawn_ground(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    surfaces: Option<&mut Assets<TerrainMaterial>>,
    zone: &mut SimZone,
) -> SceneStats {
    let mut stats = SceneStats::default();
    let t = Instant::now();
    let profile = zone.net.terrain_profile();
    profile.prepare();
    let zh = ngc_world::zone().grid().0;
    let zs = profile.surf_grid();
    stats.bake_ms = t.elapsed().as_secs_f64() * 1e3;
    // the highest point, for choosing views
    let (mut top, mut top_k) = (f32::MIN, 0);
    for (k, &v) in zh.iter().enumerate() {
        if v > top {
            (top, top_k) = (v, k);
        }
    }
    let (top_x, top_z) = (-ZONE_E + (top_k % ZONE_N) as f64 * ZONE_C, -ZONE_E + (top_k / ZONE_N) as f64 * ZONE_C);
    info!(
        "terrain ({} profile): the source grid's highest point {top:.1} m at x {top_x:.0}, z {top_z:.0}",
        profile.name()
    );

    // ---- heights and colours: main.js's terrainH (islandH with the pads, the cave bases' aprons and the landing
    // hards worked in: `SimZone::exact`) on the zone grid, then on the far grid
    let t = Instant::now();
    let ab = airbase();
    info!("air base {} at x {:.0}, z {:.0}", ab.name, ab.x, ab.z);
    let sample = |zone: &mut SimZone, x: f64, z: f64, natural: [f32; 3], stats: &mut SceneStats| -> (f32, [f32; 3]) {
        let h = zone.exact(x, z) as f32;
        // roads and pavement are drawn by world.rs as the game's own meshes; counted here for the report only
        if zone.net.road_at(x, z).is_some() {
            stats.road_cells += 1;
        }
        let c = natural;
        (h, under_water(c, h))
    };
    let n = ZONE_N;
    let mut near = Grid {
        n,
        cell: ZONE_C as f32,
        origin: -ZONE_E as f32,
        h: vec![0.0; n * n],
        col: vec![[0.0; 3]; n * n],
        w: vec![[0.0; 4]; n * n],
    };
    for j in 0..n {
        for i in 0..n {
            let k = j * n + i;
            let (x, z) = (-ZONE_E + i as f64 * ZONE_C, -ZONE_E + j as f64 * ZONE_C);
            let name = SURF_NAMES[zs[k] as usize];
            (near.h[k], near.col[k]) = sample(zone, x, z, surface_colour(name), &mut stats);
            near.w[k] = surface_weights(name);
        }
    }
    // The surface grid has one kind of ground per point, so a shore drawn straight from it is a saw (seen from the
    // air: teeth of sand in the grass, 2.5 m a tooth). The JS samples its surface map with a linear filter and gets
    // the same teeth, softened by its coarser map; here the weights are smoothed over two cells each way (two
    // passes of 1 2 1), which leaves a 5 m band for the shader's noise and height blend to break up.
    for _ in 0..2 {
        let src = near.w.clone();
        for j in 0..n {
            for i in 0..n {
                let (il, ir) = (i.saturating_sub(1), (i + 1).min(n - 1));
                let (ju, jd) = (j.saturating_sub(1), (j + 1).min(n - 1));
                let mut acc = [0.0f32; 4];
                for (jj, wj) in [(ju, 1.0f32), (j, 2.0), (jd, 1.0)] {
                    for (ii, wi) in [(il, 1.0f32), (i, 2.0), (ir, 1.0)] {
                        let p = src[jj * n + ii];
                        for c in 0..4 {
                            acc[c] += p[c] * wi * wj / 16.0;
                        }
                    }
                }
                near.w[j * n + i] = acc;
            }
        }
    }
    let m = (2.0 * FAR_E / FAR_C) as usize + 1;
    let mut far = Grid {
        n: m,
        cell: FAR_C as f32,
        origin: -FAR_E as f32,
        h: vec![0.0; m * m],
        col: vec![[0.0; 3]; m * m],
        w: vec![[-1.0, 0.0, 0.0, 0.0]; m * m],
    };
    for j in 0..m {
        for i in 0..m {
            let k = j * m + i;
            let (x, z) = (-FAR_E + i as f64 * FAR_C, -FAR_E + j as f64 * FAR_C);
            // outside the zone there is no surface grid: a first guess from the height alone
            let natural = if profile.raw_h(x, z) < 2.0 { surface_colour("sand") } else { [0.11, 0.17, 0.06] };
            (far.h[k], far.col[k]) = sample(zone, x, z, natural, &mut stats);
        }
    }
    stats.roads = zone.net.roads.len();
    stats.height_ms = t.elapsed().as_secs_f64() * 1e3;

    // ---- meshes
    let t = Instant::now();
    let plain =
        StandardMaterial { base_color: Color::WHITE, perceptual_roughness: 0.95, reflectance: 0.3, ..default() };
    // look step 2: the same material with the ground's surface shader on top (look.rs)
    // the helicopter pads the shader paints (main.js uPadP / uPadCol): where, whether the island has a cave, the H's
    // yaw, and the owner's colour at the start (SIDE_COL: neutral, the Marines, the enemy)
    let mut pads = PadData::default();
    const SIDE_COL: [[f32; 3]; 3] = [[0.8, 0.8, 0.74], [0.2, 0.75, 1.0], [0.95, 0.18, 0.1]];
    for (i, p) in zone.pads.iter().take(MAX_PADS).enumerate() {
        let site = &ngc_world::ISLANDS[p.isl];
        let cave = if site.cave() { 1.0 } else { 0.0 };
        pads.place[i] = Vec4::new(p.x as f32, p.z as f32, cave, ngc_core::jsmath::atan2(p.x, p.z) as f32);
        let c = SIDE_COL[(site.owner as usize).min(2)];
        pads.colour[i] = Vec4::new(c[0], c[1], c[2], 1.0);
        pads.n.x = (i + 1) as f32;
    }
    let surface = surfaces.map(|s| {
        s.add(TerrainMaterial {
            base: plain.clone(),
            extension: {
                let g = crate::look::ground_sets();
                TerrainSurface {
                    pads,
                    ground: g.params.clone(),
                    ground_a: g.a.clone(),
                    ground_b: g.b.clone(),
                    rt_mask: crate::rt::look().mask.clone(),
                }
            },
        })
    });
    let ground = materials.add(plain);
    // the far grid leaves out the cells the zone grid covers
    let inside = (ZONE_E - FAR_C) as f32;
    let far_origin = far.origin;
    let far_cell = far.cell;
    let covered = move |i: usize, j: usize| {
        let (x0, z0) = (far_origin + i as f32 * far_cell, far_origin + j as f32 * far_cell);
        let (x1, z1) = (x0 + far_cell, z0 + far_cell);
        x0.abs().max(x1.abs()) <= inside && z0.abs().max(z1.abs()) <= inside
    };
    for (grid, skip) in [(&near, &(|_, _| false) as &dyn Fn(usize, usize) -> bool), (&far, &covered)] {
        let mut cj = 0;
        while cj < grid.n - 1 {
            let mut ci = 0;
            while ci < grid.n - 1 {
                if let Some(mesh) = grid.chunk(ci, cj, skip) {
                    stats.verts += mesh.count_vertices();
                    stats.tris += mesh.indices().map_or(0, |i| i.len() / 3);
                    match &surface {
                        Some(s) => commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(s.clone()))),
                        None => commands.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(ground.clone()))),
                    };
                    stats.chunks += 1;
                }
                ci += CHUNK;
            }
            cj += CHUNK;
        }
    }
    stats.mesh_ms = t.elapsed().as_secs_f64() * 1e3;
    // ---- ngc-appgfx: the zone grid kept for relief.rs
    let _ = NEAR_GRID.set(near);
    info!(
        "ground: zone bake {:.0} ms, islandH on {} + {} points {:.0} ms ({} roads generated, {} points on a road), \
         {} chunks, {} vertices, {} triangles, meshing {:.0} ms",
        stats.bake_ms,
        n * n,
        m * m,
        stats.height_ms,
        stats.roads,
        stats.road_cells,
        stats.chunks,
        stats.verts,
        stats.tris,
        stats.mesh_ms
    );
    stats
}
