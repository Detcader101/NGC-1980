//! The effects' things that stay: decals (scorch marks and craters on the ground; rings, foam and oil on the sea)
//! and debris (the pieces an explosion throws, and the door gun's brass), from ngc-fx's draw lists
//! (`Decals::draw()`, `Debris::draw()`: fx.js `class Decals`, `class Debris`).
//!
//! **Decals.** fx.js's 2 x 2 atlas (`decalAtlas`: tile 0 scorch, 1 ring, 2 foam, 3 oil) is computed here with the
//! same gradients, blobs and seeds (a small canvas: radial gradients and round blobs, source-over). Two layers, as
//! the JS has: `fx.scorch` and `fx.water`.
//! - The scorch layer darkens what it lies on (`decal.wgsl` mode 0, the engine's multiply blend): the ground keeps its
//!   own light and shadow and is not lit a second time by the decal. The JS draws the scorch's colour unlit over the
//!   ground (black in sun and shade alike). A scorch lying on the ground is draped over it (a grid of up to 8 x 8
//!   cells, each corner at `groundY` + 6 cm): the JS's flat quad tilted to the normal cuts into a slope or floats over
//!   a hollow wider than a few metres. Each decal's drape is computed once (a scorch never moves) and kept.
//! - The water layer (rings, foam, oil; also the shock ring on land) is alpha blended and lit as a matt surface by
//!   the sun and the sky (mode 1), at the JS's places and sizes (flat quads: the sea is flat).
//!   Both layers are lifted by a depth bias as the JS lifts them with a polygon offset.
//!
//! **Debris and brass:** boxes, one mesh per kind rebuilt only on the frames something moved or was added, lit as
//! the JS's Lambert material is (the engine's standard material at full roughness), casting shadows.

use crate::fxdraw::{Effects, FxHost, empty_mesh, rgba_image};
use crate::huey::Ground;
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::{Shader, ShaderRef};
use ngc_fx::{Debris, Decals, Host};

const DECAL_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17ef0c1");

/// The decals' material: the atlas and the layer (x: 0 = scorch, multiplied; 1 = water, lit and blended; y: 1 = the
/// JS's look, both unlit and blended: `NGC_FX_JS=1`).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct DecalMaterial {
    #[uniform(0)]
    pub p0: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub map: Handle<Image>,
}

impl Material for DecalMaterial {
    fn fragment_shader() -> ShaderRef {
        DECAL_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        if self.p0.x < 0.5 && self.p0.y < 0.5 { AlphaMode::Multiply } else { AlphaMode::Blend }
    }
    /// fx.js's `polygonOffset` (-4, -4): pulled toward the eye, so the decal wins over the ground it lies on
    fn depth_bias(&self) -> f32 {
        64.0
    }
}

pub(crate) fn register(app: &mut App) {
    let shader = Shader::from_wgsl(include_str!("decal.wgsl"), "ngc1980/decal.wgsl");
    let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&DECAL_SHADER, shader);
    app.add_plugins(MaterialPlugin::<DecalMaterial>::default());
}

// ------------------------------------------------------------------------------------------------- the atlas

/// A small RGBA canvas (straight alpha, 0..1), with the two things fx.js draws on its atlas: a radial gradient
/// filling a rectangle, and a round blob, each composited source-over.
struct Canvas {
    w: usize,
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn over(&mut self, x: usize, y: usize, c: [f32; 4]) {
        let d = &mut self.px[y * self.w + x];
        let a = c[3] + d[3] * (1.0 - c[3]);
        if a <= 0.0 {
            return;
        }
        for k in 0..3 {
            d[k] = (c[k] * c[3] + d[k] * d[3] * (1.0 - c[3])) / a;
        }
        d[3] = a;
    }
    /// `createRadialGradient(cx, cy, r0, cx, cy, r1)` with `stops` (offset, rgba 0..255 / alpha 0..1) filling the
    /// rectangle (x0, y0, w, h)
    #[allow(clippy::too_many_arguments)]
    fn radial(&mut self, cx: f32, cy: f32, r0: f32, r1: f32, stops: &[(f32, [f32; 4])], rect: [usize; 4]) {
        for y in rect[1]..rect[1] + rect[3] {
            for x in rect[0]..rect[0] + rect[2] {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                // (inside r0 the colour is the first stop's: the canvas pads the gradient)
                let t = ((d - r0) / (r1 - r0)).clamp(0.0, 1.0);
                let mut c = stops[stops.len() - 1].1;
                for w in stops.windows(2) {
                    if t <= w[1].0 {
                        let f = ((t - w[0].0) / (w[1].0 - w[0].0).max(1e-6)).clamp(0.0, 1.0);
                        c = std::array::from_fn(|k| w[0].1[k] + (w[1].1[k] - w[0].1[k]) * f);
                        break;
                    }
                }
                self.over(x, y, [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, c[3]]);
            }
        }
    }
    /// `arc(cx, cy, r, 0, 2 pi); fill()` in one colour (rgb 0..255, alpha 0..1), its edge antialiased over a pixel
    fn blob(&mut self, cx: f32, cy: f32, r: f32, c: [f32; 4]) {
        let (x0, x1) = ((cx - r - 1.0).max(0.0) as usize, ((cx + r + 1.0) as usize).min(self.w - 1));
        let (y0, y1) = ((cy - r - 1.0).max(0.0) as usize, ((cy + r + 1.0) as usize).min(self.w - 1));
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cover = (r - d + 0.5).clamp(0.0, 1.0);
                if cover > 0.0 {
                    self.over(x, y, [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, c[3] * cover]);
                }
            }
        }
    }
}

/// fx.js `decalAtlas`: 256 x 256, four tiles of 128: scorch (a dark blotch with a ragged edge and a burnt core), ring
/// (a shockwave or ripple), foam (a speckled white blob), oil (a dark sheen with a rainbow edge). The seed is fx.js's
/// (3) and the dice are drawn in its order.
fn decal_atlas() -> Image {
    let s = 256usize;
    let h = s as f32 / 2.0;
    let mut c = Canvas { w: s, px: vec![[0.0; 4]; s * s] };
    let mut seed: u64 = 3;
    let mut r = move || {
        seed = (seed * 16807) % 2_147_483_647;
        seed as f32 / 2_147_483_647.0
    };
    let hu = h as usize;
    // scorch
    c.radial(
        h / 2.0,
        h / 2.0,
        0.0,
        h / 2.0,
        &[(0.0, [10.0, 8.0, 6.0, 0.95]), (0.55, [25.0, 20.0, 15.0, 0.75]), (1.0, [30.0, 25.0, 20.0, 0.0])],
        [0, 0, hu, hu],
    );
    for _ in 0..26 {
        let a = r() * 6.283;
        let d = h * (0.18 + r() * 0.25);
        let rr = h * (0.03 + r() * 0.07);
        let al = 0.3 + r() * 0.4;
        c.blob(h / 2.0 + a.cos() * d, h / 2.0 + a.sin() * d, rr, [15.0, 12.0, 9.0, al]);
    }
    // ring
    c.radial(
        h * 1.5,
        h / 2.0,
        h * 0.3,
        h / 2.0,
        &[(0.0, [255.0, 255.0, 255.0, 0.0]), (0.7, [255.0, 255.0, 255.0, 0.85]), (1.0, [255.0, 255.0, 255.0, 0.0])],
        [hu, 0, hu, hu],
    );
    // foam
    for _ in 0..60 {
        let a = r() * 6.283;
        let d = r().sqrt() * h * 0.42;
        let rr = h * (0.02 + r() * 0.05);
        let al = 0.25 + r() * 0.5;
        c.blob(h / 2.0 + a.cos() * d, h * 1.5 + a.sin() * d, rr, [255.0, 255.0, 255.0, al]);
    }
    // oil
    c.radial(
        h * 1.5,
        h * 1.5,
        0.0,
        h / 2.0,
        &[
            (0.0, [8.0, 8.0, 12.0, 0.85]),
            (0.6, [20.0, 15.0, 35.0, 0.6]),
            (0.8, [60.0, 40.0, 90.0, 0.35]),
            (0.9, [40.0, 90.0, 70.0, 0.25]),
            (1.0, [0.0, 0.0, 0.0, 0.0]),
        ],
        [hu, hu, hu, hu],
    );
    let mut data = vec![0u8; s * s * 4];
    for (i, p) in c.px.iter().enumerate() {
        for k in 0..4 {
            data[i * 4 + k] = (p[k].clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    rgba_image(s, s, data)
}

// ------------------------------------------------------------------------------------------------- the layers

/// The decals' and the debris' meshes and what they were built from.
#[derive(Resource)]
pub struct FxStay {
    scorch: Handle<Mesh>,
    water: Handle<Mesh>,
    debris: Handle<Mesh>,
    brass: Handle<Mesh>,
    /// each scorch slot's drape, and the matrix and opacity it was made for
    drapes: Vec<Option<([f32; 16], Vec<[f32; 3]>)>>,
    /// what the layers held when their meshes were last built (to rebuild only on change)
    last: [u64; 4],
}

/// Startup, after fxdraw.rs's `init`: the atlas, the materials, the four layers' entities.
pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut decals: ResMut<Assets<DecalMaterial>>,
    mut standard: ResMut<Assets<StandardMaterial>>,
    effects: Res<Effects>,
) {
    let js = if effects.js { 1.0 } else { 0.0 };
    let atlas = images.add(decal_atlas());
    let [scorch, water, debris, brass] = std::array::from_fn(|_| meshes.add(empty_mesh()));
    for (mesh, mode) in [(&scorch, 0.0), (&water, 1.0)] {
        let m = decals.add(DecalMaterial { p0: Vec4::new(mode, js, 0.0, 0.0), map: atlas.clone() });
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(m),
            Transform::IDENTITY,
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
    // fx.js: `new THREE.MeshLambertMaterial({ color: 0xffffff })` with an instance colour each
    let lambert = standard.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.2,
        ..default()
    });
    for mesh in [&debris, &brass] {
        commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(lambert.clone()), Transform::IDENTITY, NoFrustumCulling));
    }
    commands.insert_resource(FxStay { scorch, water, debris, brass, drapes: Vec::new(), last: [u64::MAX; 4] });
}

/// A cheap fingerprint of a draw list (to rebuild a mesh only when it changed).
fn print(a: &[f32], b: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ a.len() as u64;
    for v in a.iter().chain(b) {
        h = (h ^ v.to_bits() as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn mat4(m: &[f32]) -> Mat4 {
    Mat4::from_cols_slice(m)
}

/// fx.js `DVS`: a tile of the 2 x 2 atlas from the plane's uv (three's v up; the image's rows down).
fn atlas_uv(lx: f32, lz: f32, tile: f32) -> [f32; 2] {
    let (u, v) = (lx + 0.5, 0.5 - lz);
    let (tx, ty) = (tile % 2.0, (tile / 2.0).floor());
    [(u + tx) * 0.5, 1.0 - (v + 1.0 - ty) * 0.5]
}

#[derive(Default)]
struct Build {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Build {
    fn into_mesh(self, mesh: &mut Mesh) {
        if self.idx.is_empty() {
            *mesh = empty_mesh();
            return;
        }
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.col);
        m.insert_indices(Indices::U32(self.idx));
        *mesh = m;
    }
}

/// The drape of one scorch decal: its quad on a grid, each corner set on the ground 6 cm up; `None` when the decal
/// does not lie on the ground (a mark on something standing on it: drawn flat, as the JS draws it).
fn drape(m: &Mat4, host: &FxHost) -> Option<Vec<[f32; 3]>> {
    let c = m.transform_point3(Vec3::ZERO);
    let gy = host.ground_y(c.x as f64, c.z as f64) as f32;
    if (c.y - gy).abs() > 0.5 || host.is_water(c.x as f64, c.z as f64) {
        return None;
    }
    let size = m.x_axis.truncate().length();
    let k = (size / 1.5).ceil().clamp(1.0, 8.0) as usize;
    let mut out = Vec::with_capacity((k + 1) * (k + 1));
    for j in 0..=k {
        for i in 0..=k {
            let (lx, lz) = (i as f32 / k as f32 - 0.5, j as f32 / k as f32 - 0.5);
            let p = m.transform_point3(Vec3::new(lx, 0.0, lz));
            out.push([p.x, host.ground_y(p.x as f64, p.z as f64) as f32 + 0.06, p.z]);
        }
    }
    Some(out)
}

/// One decal layer. `drapes`: the scorch layer's kept drapes (None: flat quads, as the JS draws them). `dust`: a
/// ring (tile 1) on dry ground is tinted as dust (the JS's shock ring is white wherever it lies; on land a blast
/// throws a ring of dust, not of foam).
fn decal_layer(
    d: &Decals,
    mut drapes: Option<&mut Vec<Option<([f32; 16], Vec<[f32; 3]>)>>>,
    host: &FxHost,
    dust: bool,
) -> Build {
    let (m, ad) = d.draw();
    let mut b = Build::default();
    if let Some(dr) = drapes.as_mut() {
        dr.resize(d.count, None);
    }
    for i in 0..d.count {
        let (a, tile) = (ad[i * 4 + 2], ad[i * 4 + 3]);
        if a <= 0.004 {
            continue;
        }
        let key: [f32; 16] = std::array::from_fn(|k| m[i * 16 + k]);
        let mm = mat4(&key);
        let n = mm.y_axis.truncate().normalize_or(Vec3::Y).to_array();
        let draped = drapes.as_mut().and_then(|dr| {
            if dr[i].as_ref().is_none_or(|(k, _)| *k != key) {
                dr[i] = drape(&mm, host).map(|v| (key, v));
            }
            dr[i].as_ref().map(|(_, v)| v)
        });
        let c = mm.w_axis;
        let rgb = if dust && tile == 1.0 && !host.is_water(c.x as f64, c.z as f64) {
            [0.68, 0.58, 0.44]
        } else {
            [1.0, 1.0, 1.0]
        };
        let col = [rgb[0], rgb[1], rgb[2], a];
        let base = b.pos.len() as u32;
        match draped {
            Some(v) => {
                let k = ((v.len() as f32).sqrt() as usize) - 1;
                for j in 0..=k {
                    for ii in 0..=k {
                        let (lx, lz) = (ii as f32 / k as f32 - 0.5, j as f32 / k as f32 - 0.5);
                        b.pos.push(v[j * (k + 1) + ii]);
                        b.nrm.push(n);
                        b.uv.push(atlas_uv(lx, lz, tile));
                        b.col.push(col);
                    }
                }
                let w = (k + 1) as u32;
                for j in 0..k as u32 {
                    for ii in 0..k as u32 {
                        let q = base + j * w + ii;
                        b.idx.extend_from_slice(&[q, q + w, q + 1, q + 1, q + w, q + w + 1]);
                    }
                }
            }
            None => {
                for (lx, lz) in [(-0.5f32, -0.5f32), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                    b.pos.push(mm.transform_point3(Vec3::new(lx, 0.0, lz)).to_array());
                    b.nrm.push(n);
                    b.uv.push(atlas_uv(lx, lz, tile));
                    b.col.push(col);
                }
                b.idx.extend_from_slice(&[base, base + 3, base + 1, base + 1, base + 3, base + 2]);
            }
        }
    }
    b
}

/// A piece (fx.js `BoxGeometry(1, 1, 1)` scaled, turned and placed by its instance matrix) as a chunk: the box's
/// eight corners each pulled in toward the middle by a fixed share per slot (0 to 45 %), the six faces split into
/// flat-shaded triangles. Departure: the JS throws boxes, which read as black cubes in the air; a chunk of earth,
/// concrete or plating is not square. The size, the motion and the colour are the JS's.
fn debris_layer(d: &Debris, js: bool) -> Build {
    let (m, c) = d.draw();
    let mut b = Build::default();
    // the faces as corner indices (corner k = x bit 0, y bit 1, z bit 2), counter-clockwise from outside
    const FACES: [[usize; 4]; 6] = [[1, 3, 7, 5], [0, 4, 6, 2], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [0, 2, 3, 1]];
    for i in 0..d.count {
        let mm = mat4(&m[i * 16..i * 16 + 16]);
        // a sunk piece (sink 50 m) is out of sight
        if mm.w_axis.y < -20.0 {
            continue;
        }
        let col = [c[i * 3], c[i * 3 + 1], c[i * 3 + 2], 1.0];
        let corners: [Vec3; 8] = std::array::from_fn(|k| {
            let h =
                ((i as u32).wrapping_mul(2_654_435_761) ^ (k as u32).wrapping_mul(40_503)).wrapping_mul(2_246_822_519);
            let pull = if js { 1.0 } else { 1.0 - 0.45 * ((h >> 8) & 0xffff) as f32 / 65535.0 };
            let p = Vec3::new((k & 1) as f32 - 0.5, ((k >> 1) & 1) as f32 - 0.5, ((k >> 2) & 1) as f32 - 0.5) * pull;
            mm.transform_point3(p)
        });
        for q in FACES {
            for tri in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let (p0, p1, p2) = (corners[tri[0]], corners[tri[1]], corners[tri[2]]);
                let n = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Y).to_array();
                let base = b.pos.len() as u32;
                for p in [p0, p1, p2] {
                    b.pos.push(p.to_array());
                    b.nrm.push(n);
                    b.uv.push([0.0, 0.0]);
                    b.col.push(col);
                }
                b.idx.extend_from_slice(&[base, base + 1, base + 2]);
            }
        }
    }
    b
}

/// Each frame after fxdraw.rs's `draw`: the layers whose draw lists changed are rebuilt.
pub fn draw(
    effects: Res<Effects>,
    ground: Res<Ground>,
    stay: Option<ResMut<FxStay>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Some(mut stay) = stay else { return };
    let stay = &mut *stay;
    let fx = &effects.fx;
    let host = FxHost(&ground);
    let js = effects.js;
    let lists: [(&[f32], &[f32]); 4] = [
        fx.scorch.draw(),
        fx.water.draw(),
        fx.debris.draw(),
        fx.casings.as_ref().map_or((&[][..], &[][..]), |c| c.draw()),
    ];
    for (k, (a, b)) in lists.iter().enumerate() {
        let p = print(a, b);
        if p == stay.last[k] {
            continue;
        }
        stay.last[k] = p;
        let build = match k {
            0 => decal_layer(&fx.scorch, (!js).then_some(&mut stay.drapes), &host, false),
            1 => decal_layer(&fx.water, None, &host, !js),
            2 => debris_layer(&fx.debris, js),
            _ => fx.casings.as_ref().map_or_else(Build::default, |c| debris_layer(c, js)),
        };
        let handle = [&stay.scorch, &stay.water, &stay.debris, &stay.brass][k];
        if let Some(mut mesh) = meshes.get_mut(handle) {
            build.into_mesh(&mut mesh);
        }
    }
}
