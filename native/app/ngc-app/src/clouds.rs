//! The clouds: the JS's cumulus slab (game/js/renderkit/atmosphere.js `rkClouds`) over the engine's sky.
//!
//! What is here: the tileable noise texture (`cloudNoise`: R the cumulus field, G the detail, B the billows; the same
//! integer hash and the same octaves as the JS, so the same field), a shell round the camera that the shader
//! (`cloud.wgsl`) marches the slab through, and the system that keeps the shell on the camera.
//!
//! The shell is a box of 120 km, far beyond the ground (the far grid ends 12 km out): where the ground is nearer the
//! depth test hides the clouds behind it, which is right for a camera below the cloud base (1,650 m). A camera in or
//! above the slab is not handled: the JS has a cloud floor for that.
//!
//! **Their shadows** (look step 14): a second shell with [`CloudShadeMaterial`] multiplies the picture under the
//! clouds (cloud_shade.wgsl: one pass for everything, where the JS has a hook in every surface shader).

use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat};
use bevy::shader::{Shader, ShaderRef};

/// The clouds' shader, compiled into the program.
const CLOUD_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0007");

/// atmosphere.js `ATMO`: the cloud base and the slab's thickness (m), the noise's tile (m), the fair-weather
/// coverage.
const CLOUD_BASE: f32 = 1650.0;
const CLOUD_THICK: f32 = 750.0;
const CLOUD_SCALE: f32 = 11000.0;
const COVER_FAIR: f32 = 0.42;

/// The clouds' material: the slab's numbers and the noise.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct CloudMaterial {
    /// coverage, grey, 1 = look step 16 (the clouds shade themselves)
    #[uniform(0)]
    pub p0: Vec4,
    /// base, thickness, tile
    #[uniform(0)]
    pub p1: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub noise: Handle<Image>,
}

impl Material for CloudMaterial {
    fn fragment_shader() -> ShaderRef {
        CLOUD_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
}

/// The clouds' shadows' shader.
const CLOUD_SHADE_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0008");

/// The shadows' strength. atmosphere.js gives its surface shaders 0.38 of the SUN's light to take away; this pass
/// takes from the sun's and the sky's light together (cloud_shade.wgsl says why), and the sun is about three
/// quarters of the light on open ground.
const SHADE_STRENGTH: f32 = 0.3;

/// The clouds' shadows: the same numbers and noise, multiplied into the picture (cloud_shade.wgsl).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct CloudShadeMaterial {
    /// coverage, grey, the shadow's strength
    #[uniform(0)]
    pub p0: Vec4,
    /// base, thickness, tile
    #[uniform(0)]
    pub p1: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub noise: Handle<Image>,
}

impl Material for CloudShadeMaterial {
    fn fragment_shader() -> ShaderRef {
        CLOUD_SHADE_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Multiply
    }
}

/// Registers the clouds' material and shader.
pub struct CloudPlugin;

impl Plugin for CloudPlugin {
    fn build(&self, app: &mut App) {
        let shader = Shader::from_wgsl(include_str!("cloud.wgsl"), "ngc1980/cloud.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&CLOUD_SHADER, shader);
        let shader = Shader::from_wgsl(include_str!("cloud_shade.wgsl"), "ngc1980/cloud_shade.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&CLOUD_SHADE_SHADER, shader);
        app.add_plugins((MaterialPlugin::<CloudMaterial>::default(), MaterialPlugin::<CloudShadeMaterial>::default()));
    }
}

/// The shell the clouds are drawn on.
#[derive(Component)]
pub struct CloudShell;

/// The box the clouds' shadows are drawn on: a metre across, round the eye. (Not the clouds' shell: that is 60 km
/// out and the depth test hides it behind every piece of ground, which is the ground this pass must darken. Seen
/// 2026-11-13: on the far shell the pass changed nothing. Close to the eye the box is in front of everything, and
/// the shader finds what is behind each pixel in the depth the opaque scene left.)
#[derive(Component)]
pub struct ShadeBox;

/// atmosphere.js `cloudNoise(256)`: R the cumulus field (stretched so that coverage thresholds spread evenly), G the
/// detail, B the billows; tileable. With its mips (2 x 2 boxes).
fn cloud_noise() -> Image {
    const N: usize = 256;
    // the JS's hash on 32-bit integers (`Math.imul`, `>>>`)
    let hash = |x: i32, y: i32, s: i32| -> f64 {
        let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ s.wrapping_mul(1_442_695_041);
        h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
        ((h ^ ((h as u32) >> 16) as i32) as u32) as f64 / 4_294_967_296.0
    };
    let vnoise = |x: f64, y: f64, p: i32, s: i32| -> f64 {
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let (fx, fy) = (x - i as f64, y - j as f64);
        let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let (a, b) = (hash(i % p, j % p, s), hash((i + 1) % p, j % p, s));
        let (c, d) = (hash(i % p, (j + 1) % p, s), hash((i + 1) % p, (j + 1) % p, s));
        a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
    };
    let fbm = |x: f64, y: f64, p0: i32, oct: i32, s: i32, billow: bool| -> f64 {
        let (mut f, mut a, mut n, mut p) = (0.0, 0.5, 0.0, p0);
        for o in 0..oct {
            let mut q = vnoise(x * p as f64, y * p as f64, p, s + o * 17);
            if billow {
                q = 1.0 - (q * 2.0 - 1.0).abs();
            }
            f += q * a;
            n += a;
            a *= 0.5;
            p *= 2;
        }
        f / n
    };
    let mut level = vec![0u8; N * N * 4];
    for j in 0..N {
        for i in 0..N {
            let (x, y, k) = (i as f64 / N as f64, j as f64 / N as f64, (j * N + i) * 4);
            let r = fbm(x, y, 5, 5, 1, false);
            let g = fbm(x, y, 8, 4, 2, false);
            let b = fbm(x, y, 12, 3, 3, true);
            // (a Uint8Array takes the integer part)
            level[k] = ((r - 0.5) * 1.9 * 255.0 + 128.0).clamp(0.0, 255.0) as u8;
            level[k + 1] = (g * 255.0) as u8;
            level[k + 2] = (b * 255.0) as u8;
            level[k + 3] = 255;
        }
    }
    // the mip chain
    let (mut data, mut levels, mut side) = (Vec::new(), 0u32, N);
    loop {
        data.extend_from_slice(&level);
        levels += 1;
        if side == 1 {
            break;
        }
        let half = side / 2;
        let mut next = vec![0u8; half * half * 4];
        for j in 0..half {
            for i in 0..half {
                for c in 0..4 {
                    let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|(di, dj)| level[((j * 2 + dj) * side + i * 2 + di) * 4 + c] as u32)
                        .sum();
                    next[(j * half + i) * 4 + c] = ((s + 2) / 4) as u8;
                }
            }
        }
        (level, side) = (next, half);
    }
    let mut image = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = levels;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..default()
    });
    image
}

/// A box of half side `h` seen from inside (its faces wound towards the centre).
fn shell_mesh(h: f32) -> Mesh {
    let pos: Vec<[f32; 3]> = (0..8)
        .map(|k| [if k & 1 == 0 { -h } else { h }, if k & 2 == 0 { -h } else { h }, if k & 4 == 0 { -h } else { h }])
        .collect();
    // each face as two triangles, counter-clockwise seen from the centre
    let quads: [[u32; 4]; 6] = [[0, 2, 6, 4], [1, 5, 7, 3], [0, 4, 5, 1], [2, 3, 7, 6], [0, 1, 3, 2], [4, 6, 7, 5]];
    let idx: Vec<u32> = quads.iter().flat_map(|q| [q[0], q[1], q[2], q[0], q[2], q[3]]).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; 8]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Makes the noise and the shell (and, from look step 14, the shell that shades the ground). Runs once.
pub fn init(
    mut commands: Commands,
    args: Res<crate::Args>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
    mut shades: ResMut<Assets<CloudShadeMaterial>>,
) {
    let t = std::time::Instant::now();
    let noise = images.add(cloud_noise());
    info!("clouds: the noise in {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    let shell = meshes.add(shell_mesh(60_000.0));
    if args.look >= 14 {
        commands.spawn((
            Mesh3d(meshes.add(shell_mesh(0.5))),
            MeshMaterial3d(shades.add(CloudShadeMaterial {
                p0: Vec4::new(COVER_FAIR, 0.0, SHADE_STRENGTH, 0.0),
                p1: Vec4::new(CLOUD_BASE, CLOUD_THICK, CLOUD_SCALE, 0.0),
                noise: noise.clone(),
            })),
            Transform::IDENTITY,
            ShadeBox,
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
    commands.spawn((
        Mesh3d(shell),
        MeshMaterial3d(materials.add(CloudMaterial {
            p0: Vec4::new(COVER_FAIR, 0.0, if args.look >= 16 { 1.0 } else { 0.0 }, 0.0),
            p1: Vec4::new(CLOUD_BASE, CLOUD_THICK, CLOUD_SCALE, 0.0),
            noise,
        })),
        Transform::IDENTITY,
        CloudShell,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

/// Keeps the shells round the camera, their centres 40 km ahead of it: the engine draws transparent things from the
/// farthest centre to the nearest, and the clouds and their shadows must be drawn before the dust and smoke that
/// stand in front of them (a shell centred on the camera would be the nearest thing of all and be drawn last, over
/// the dust). The shader takes its rays from the eye, so where the box's centre is does not matter to the picture.
pub fn follow(
    cam: Single<&Transform, (crate::MainCam, Without<CloudShell>, Without<ShadeBox>)>,
    mut shell: Query<&mut Transform, (With<CloudShell>, Without<ShadeBox>)>,
    mut shade: Query<&mut Transform, (With<ShadeBox>, Without<CloudShell>)>,
) {
    for mut t in &mut shell {
        t.translation = cam.translation + *cam.forward() * 40_000.0;
    }
    // the shadows' box sits on the eye: it is the nearest transparent thing and is drawn last, over the ground
    // and over the dust in front of it (a puff under a cloud is darkened with the ground behind it)
    for mut t in &mut shade {
        t.translation = cam.translation;
    }
}
