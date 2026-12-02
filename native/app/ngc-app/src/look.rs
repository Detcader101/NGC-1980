//! The MW2019 look in the native build, step by step after docs/ngc1980/MW2019-LOOK.md.
//!
//! **Step 1 (this file so far): what the engine itself provides for the image and for contact detail.**
//! - ground-truth ambient occlusion (the engine's GTAO: the plan's "GTAO-class AO with a horizon search and a
//!   temporal filter"), so that creases, wheel wells and the gap under a vehicle darken;
//! - contact shadows (a short screen-space ray towards the sun), for the small shadows a shadow map 4 km long
//!   cannot hold: under a tyre, behind a switch;
//! - shadow edges filtered over time with the temporal anti-aliasing instead of a fixed blur;
//! - a restrained film grade: a little less saturation, a little more contrast in the midtones.
//!
//! **Step 2: the ground's surface** (`terrain.wgsl`, an extension of the engine's standard material): the terrain's
//! flat class colours become fields of lusher and drier grass worn to soil in places, bedded rock on the slopes,
//! a wet band at the water line and a surface bump, all from noise on the world position (no textures yet).
//! The native build's own, not a port of renderkit/terrainmat.js.
//!
//! **Step 3: the sea's surface** (`sea.wgsl`, the same kind of extension): four scales of moving small waves, their
//! slopes as the normal, the slope too small for a pixel as roughness; the engine lights it (sun glitter, sky by
//! Fresnel). The native build's own, not a port of renderkit/ocean.js.
//!
//! **Step 4: the units' surface** (`unit.wgsl`, the material of every model part): a PORT of the unit half of
//! renderkit/detail.js. Dust mottling, paint worn to bare metal, panel lines, streaks down the sides, grime
//! underneath, a paint grain, roughness that varies with it and a bump, on every material the JS gives the detail
//! to (`ngc_geo::Material::detail`), from the JS's own noise tile (`ngc_geo::detailnoise`).
//!
//! **Step 5: the built world's surface** (the same shader and material): a PORT of the world half of
//! renderkit/detail.js. Houses, walls, roads, pads and the air base are vertex-coloured merged geometry with a
//! surface class per triangle (`rkSurf`, which the world-model port carries): plaster, concrete, sandbags, tarmac,
//! painted steel, wood, brick, stone, clay tile, slate, corrugated iron, earth, turf, canvas, worn markings, window
//! glass, each with its pattern, bump and roughness, and the baked contact occlusion.
//!
//! **Step 6: trees** is `nature.rs`.
//!
//! **Step 7: texture sets on the built world** (`matlib.rs`, the same shader and material): seven CC0 photoscans
//! (plaster, brick, wall and floor concrete, asphalt, gravel, planks) sampled in the face's frame by surface class,
//! as the JS's renderkit/matlib.js does on its ngc/look-materials branch: an albedo factor on the game's own
//! colour, the scan's slopes as the normal, its roughness and occlusion, dust in the hollows of up-facing
//! surfaces; the procedural micro-pattern of step 5 steps back where a set applies.
//!
//! `--look 0` runs without any of it (the before picture), `--look 1` with step 1 only, `--look 2` without the sea,
//! `--look 3` without the units' surface, `--look 4` without the world's, `--look 5` without trees, `--look 6`
//! without the texture sets, `--look 7` without the ground clutter.
//!
//! **Step 8: grass, bushes and stones round the camera** is `clutter.rs`.
//!
//! **Step 9: the ground's materials** (`terrain.wgsl`, `matlib.rs`'s ground set, the surface weights ground.rs gives
//! each vertex): nine CC0 photoscans of ground splatted by the rules of the JS's renderkit/terrainmat.js `rtSplat`
//! and main.js's terrain shader: what the zone's surface map says lies there, lush / dry / meadow grass by noise,
//! soil patches, rock where grass is steep, the strongest four height-blended, anti-tiled, the rock triplanar.
//! `--look 8` runs without it.
//!
//! **Step 10: the effects** is `fxdraw.rs`.
//!
//! **Step 11: auto exposure** (the engine's, with a curve of this file's: [`AutoExposureLook`]): the camera's fixed
//! exposure stays the starting point, and the view's own brightness corrects it part of the way, so that a white
//! apron in the sun, a wood in shade and a cockpit's interior each sit inside the picture's range.
//!
//! Not here yet: sun shafts and air density (volumetric fog),
//! reflections on wet surfaces and water, soft penumbrae (PCSS), grain / vignette / lens effects.

use bevy::asset::uuid_handle;
use bevy::light::ShadowFilteringMethod;
use bevy::math::cubic_splines::LinearSpline;
use bevy::pbr::{ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::post_process::auto_exposure::{AutoExposure, AutoExposureCompensationCurve, AutoExposurePlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection};
use bevy::shader::{Shader, ShaderRef};
use ngc_geo::detailnoise::{DETAIL_BUMP, DETAIL_FAR, noise_texture};
use std::sync::OnceLock;

/// The ground's surface shader, compiled into the program (it has no asset folder beside it).
pub(crate) const TERRAIN_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0001");

/// The most pads the terrain shader takes (the zone has 17: one an island).
pub const MAX_PADS: usize = 24;

/// The helicopter pads the terrain shader paints (main.js `uPadP` / `uPadCol`).
#[derive(ShaderType, Debug, Clone)]
pub struct PadData {
    /// x: how many pads follow
    pub n: Vec4,
    /// per pad: x, z, 1 on a cave island (no concrete apron round it), the H's yaw (`atan2(p.x, p.z)`)
    pub place: [Vec4; MAX_PADS],
    /// per pad: its owner's colour (main.js `SIDE_COL`: neutral, the Marines, the enemy), linear
    pub colour: [Vec4; MAX_PADS],
}

impl Default for PadData {
    fn default() -> Self {
        PadData { n: Vec4::ZERO, place: [Vec4::ZERO; MAX_PADS], colour: [Vec4::ZERO; MAX_PADS] }
    }
}

/// The ground's texture sets as `terrain.wgsl` takes them (its `GroundParams`).
#[derive(ShaderType, Debug, Clone)]
pub struct GroundParams {
    /// x: 1 = step 9 is on (the ground's materials are splatted from the arrays)
    pub p0: Vec4,
    /// per array layer (matlib.rs `GROUND_LAYERS`): the mean correction for r, g, b and the gain
    pub k: [Vec4; GROUND_N],
}

/// The ground set's layers.
pub const GROUND_N: usize = 9;

impl Default for GroundParams {
    fn default() -> Self {
        GroundParams { p0: Vec4::ZERO, k: [Vec4::ONE; GROUND_N] }
    }
}

/// Step 2's extension of the standard material: the ground's scales are in the shader; the pads it paints come in
/// here, and from step 9 the ground's texture sets (two array textures: matlib.rs).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct TerrainSurface {
    #[uniform(100)]
    pub pads: PadData,
    #[uniform(101)]
    pub ground: GroundParams,
    #[texture(102, dimension = "2d_array")]
    #[sampler(103)]
    pub ground_a: Handle<Image>,
    #[texture(104, dimension = "2d_array")]
    #[sampler(105)]
    pub ground_b: Handle<Image>,
    /// the rays' result at each pixel (rt.rs, rtsun.wgsl)
    #[texture(106)]
    #[sampler(107)]
    pub rt_mask: Handle<Image>,
}

/// The ground's texture sets, set once by [`LookPlugin`]: what ground.rs puts into its [`TerrainSurface`].
pub struct GroundSets {
    pub params: GroundParams,
    pub a: Handle<Image>,
    pub b: Handle<Image>,
}

static GROUND: OnceLock<GroundSets> = OnceLock::new();

/// The ground's texture sets (one-texel arrays and `p0.x = 0` below `--look 9`).
pub fn ground_sets() -> &'static GroundSets {
    GROUND.get().expect("LookPlugin is added before the ground is spawned")
}

impl MaterialExtension for TerrainSurface {
    fn fragment_shader() -> ShaderRef {
        TERRAIN_SHADER.into()
    }
}

/// The sea's surface shader.
const SEA_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0002");

/// Step 3's extension of the standard material for the sea sheet. From ngc/native-appgfx it takes what the
/// reflection rays met (rt.rs: `--rt reflections`) and the rays' texture whose stamp says the texel is this frame's.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct SeaSurface {
    #[texture(100)]
    #[sampler(101)]
    pub rt_mask: Handle<Image>,
    #[texture(102)]
    #[sampler(103)]
    pub rt_refl: Handle<Image>,
}

impl SeaSurface {
    /// The sea's extension with the rays' textures.
    pub fn new() -> Self {
        let rt = crate::rt::look();
        SeaSurface { rt_mask: rt.mask.clone(), rt_refl: rt.refl.clone() }
    }
}

impl MaterialExtension for SeaSurface {
    fn fragment_shader() -> ShaderRef {
        SEA_SHADER.into()
    }
}

/// The sea's material from step 3 on.
pub type SeaMaterial = ExtendedMaterial<StandardMaterial, SeaSurface>;

/// The terrain's material from step 2 on.
pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainSurface>;

/// The units' surface shader.
const UNIT_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0003");

/// The uniforms of `unit.wgsl` (its `UnitParams`).
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct UnitParams {
    /// x: 0 = no detail, 1 = a unit's, 2 = the world's; y: scale (a unit) or the class of geometry without
    /// `rkSurf` (the world); z: dust (a unit) or 1 when the texture sets are on (the world); w: wear
    pub p0: Vec4,
    /// x: wetness, y: camouflage, z: panel size (m), w: streak
    pub p1: Vec4,
    /// x: the detail's range (m), y: bump strength, z: 1 = show the face kinds (a check), w: an interior's share of
    /// the screen-space occlusion given back (0 = not an interior)
    pub p2: Vec4,
    pub dust_color: Vec4,
    pub bare_color: Vec4,
    pub camo_color: Vec4,
    pub streak_color: Vec4,
    /// per texture set (matlib.rs `LAYERS`): the measured mean correction for r, g, b and the perceptual gain
    pub mat_k: [Vec4; 7],
    /// x: step 15, the light the ground throws back (0 = off, 1 = as measured; `NGC_BOUNCE` scales it for a trial);
    /// y: step 17, the share of the model's baked occlusion taken off its fill light (0 = off; `NGC_BAKE`);
    /// w: the relief's strength on the texture sets (parallax occlusion, unit.wgsl `relief_march`; 0 = off)
    pub p3: Vec4,
}

/// Step 4's extension of the standard material: what renderkit/detail.js `applyUnitDetail` hands its shader.
/// With `params.p0.x` at 0 the material is the plain standard one.
///
/// It is BINDLESS, as the standard material is: its data goes into one shared array and its texture into the
/// shared texture arrays, each found through an index table (binding 100: entries 50 the data, 51 the texture, 52
/// its sampler; the data array is binding 101). An extension that is not makes the whole material non-bindless,
/// and every model part then leaves the engine's batched drawing: measured 2026-11-13 at the motor pool, 9.9 ms a
/// frame against 4.5 ms with the detail switched off in both.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
#[data(50, UnitParams, binding_array(101))]
#[bindless(index_table(range(50..59), binding(100)))]
pub struct UnitSurface {
    pub params: UnitParams,
    /// the noise tile (`ngc_geo::detailnoise`)
    #[texture(51)]
    #[sampler(52)]
    pub noise: Handle<Image>,
    /// the texture sets' two arrays (matlib.rs): A = albedo factor + height, B = slopes, roughness, occlusion
    #[texture(53, dimension = "2d_array")]
    #[sampler(54)]
    pub mat_a: Handle<Image>,
    #[texture(55, dimension = "2d_array")]
    #[sampler(56)]
    pub mat_b: Handle<Image>,
    /// the rays' result at each pixel (rt.rs: the sun's shadow by rays), read by `textureLoad` (rtsun.wgsl)
    #[texture(57)]
    #[sampler(58)]
    pub rt_mask: Handle<Image>,
}

impl From<&UnitSurface> for UnitParams {
    fn from(s: &UnitSurface) -> Self {
        s.params
    }
}

impl MaterialExtension for UnitSurface {
    fn fragment_shader() -> ShaderRef {
        UNIT_SHADER.into()
    }
}

/// The material of every model part (model.rs).
pub type UnitMaterial = ExtendedMaterial<StandardMaterial, UnitSurface>;

/// What the model adapter needs to know of the look, set once by [`LookPlugin`].
pub struct Units {
    /// step 4 is on: detailed materials get their detail, and their meshes the positions it needs
    pub on: bool,
    /// step 5 is on: the built world's materials get theirs
    pub world: bool,
    pub noise: Handle<Image>,
    /// step 7 is on: the world's surfaces take their texture sets
    pub sets: bool,
    /// the texture sets' arrays and measured corrections (matlib.rs)
    pub mat_a: Handle<Image>,
    pub mat_b: Handle<Image>,
    pub mat_k: [Vec4; 7],
    /// 1 = draw the face kinds instead of the lit surface (`NGC_UNIT_KINDS=1`: a check of the face frames)
    pub kinds: f32,
    /// step 15 is on: how much of the ground's light the units and the built world get (1 = as measured)
    pub bounce: f32,
    /// step 17 is on: how much of the occlusion baked into a unit's model is taken off its fill light (bake.rs)
    pub bake: f32,
    /// the relief's strength on the built world's texture sets (`--relief`; 0 = flat as before)
    pub relief: f32,
}

static UNITS: OnceLock<Units> = OnceLock::new();

/// The units' look. (Set before anything is spawned: the plugin is added before the startup systems run.)
pub fn units() -> &'static Units {
    UNITS.get().expect("LookPlugin is added before any model is spawned")
}

/// A model material's extension: its detail when it has one and step 4 is on, nothing otherwise.
pub fn unit_surface(m: &ngc_geo::Material) -> UnitSurface {
    let u = units();
    let interior = if m.patches.iter().any(|p| p == INTERIOR) { INTERIOR_GIVEN_BACK } else { 0.0 };
    let mut params = UnitParams {
        p2: Vec4::new(DETAIL_FAR as f32, DETAIL_BUMP as f32, u.kinds, interior),
        mat_k: u.mat_k,
        p3: Vec4::new(u.bounce, u.bake, 0.0, u.relief),
        ..default()
    };
    if let Detail::World(class) = detail_of(m) {
        params.p0 = Vec4::new(2.0, class, if u.sets { 1.0 } else { 0.0 }, 0.0);
    }
    if let Some(d) = m.detail.as_ref().filter(|_| detail_of(m) == Detail::Unit) {
        let rgb = |c: ngc_core::three::Color| Vec4::new(c.r as f32, c.g as f32, c.b as f32, 1.0);
        params = UnitParams {
            p0: Vec4::new(1.0, d.scale as f32, d.dust as f32, d.wear as f32),
            p1: Vec4::new(d.wetness as f32, d.camouflage as f32, d.panel as f32, d.streak as f32),
            p2: params.p2,
            p3: params.p3,
            mat_k: params.mat_k,
            dust_color: rgb(d.dust_color),
            bare_color: rgb(d.bare_color),
            camo_color: rgb(d.camo_color),
            streak_color: rgb(d.streak_color),
        };
    }
    UnitSurface {
        params,
        noise: u.noise.clone(),
        mat_a: u.mat_a.clone(),
        mat_b: u.mat_b.clone(),
        rt_mask: crate::rt::look().mask.clone(),
    }
}

/// The mark the program puts on the materials of a cockpit's interior (in `Material::patches`, the list of shader
/// patches by name) before it spawns the model.
///
/// Why: the ambient occlusion of step 1 works on the depth picture, and from the pilot's seat that picture is an
/// enclosure a hand's breadth away on every side: it shuts the sky's light out of an interior the sun rarely
/// reaches (measured 2026-11-13 on a door post seen from the seat: half its light gone). A glazed cockpit is lit
/// through its windows. For these materials the shader gives most of the screen-space occlusion back, which keeps
/// the creases between the instruments a little darker and the rest lit by the sky as before step 1 (and as the
/// JS lights a cockpit: "cockpits keep the sun through the glass", renderkit/light2.js).
/// The helicopter's body carries the mark too while the view is from inside (huey.rs).
pub const INTERIOR: &str = "ngc:interior";

/// The share of the screen-space occlusion an interior is given back.
const INTERIOR_GIVEN_BACK: f32 = 0.8;

/// Which surface detail a material's parts are drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detail {
    None,
    /// a unit's (`Material::detail`, renderkit/detail.js `applyUnitDetail`)
    Unit,
    /// the built world's, with the class of geometry that has no `rkSurf` (the `rkworldDetail:<class>` patch,
    /// world/gfx.js `worldMaterial({ detail })`)
    World(f32),
}

/// The detail a material is drawn with: its step is on, the material carries it, and it is opaque (its meshes'
/// colour alpha then is free to carry a coordinate: model.rs `mesh_of`, unit.wgsl).
pub fn detail_of(m: &ngc_geo::Material) -> Detail {
    let u = units();
    if m.transparent || m.alpha_test != 0.0 {
        return Detail::None;
    }
    if u.on && m.detail.is_some() {
        return Detail::Unit;
    }
    let class = m.patches.iter().find_map(|p| p.strip_prefix("rkworldDetail:")).and_then(|c| c.parse::<f32>().ok());
    match class {
        Some(c) if u.world => Detail::World(c),
        _ => Detail::None,
    }
}

/// Registers what the look needs from the engine. `level` is `--look`.
pub struct LookPlugin {
    pub level: u8,
    /// `--relief`: the parallax occlusion's strength on the built world (1 = the sets' measured depths, 0 = off)
    pub relief: f32,
    /// `--dof s`: the depth of field down the sights on foot (an eye's pupil of 3 mm x s; 0 = off): [`sight_focus`]
    pub dof: f32,
    /// a `--shot` run: the exposure settles in a fraction of a second, so that a picture is of the settled view
    pub still: bool,
}

/// Step 11's auto exposure: how the metered brightness of the view (the mean log2 luminance of the picture before
/// tone mapping, the darkest tenth and the brightest twentieth left out) becomes a correction in stops.
///
/// The engine's own rule is full adaptation: every view is brought to the same mean, so a white apron and a dark
/// wood come out equally grey. An eye and a camera's meter do less. Here a view metered at `pivot` is corrected by
/// `bias` stops, and each stop the view is brighter or darker than that is given back by `adapt` of a stop.
/// `NGC_AE=adapt,pivot,bias` in the environment overrides the three (for calibrating from pictures).
#[derive(Resource, Clone)]
pub struct AutoExposureLook {
    pub adapt: f32,
    pub pivot: f32,
    pub bias: f32,
    curve: Handle<AutoExposureCompensationCurve>,
    still: bool,
}

impl AutoExposureLook {
    /// For the report of a `--shot` run.
    pub fn summary(&self) -> String {
        format!(
            "auto exposure: a view metered at {} is corrected by {} stops, and {} of each stop away from that is given back\n",
            self.pivot, self.bias, self.adapt
        )
    }
}

/// Puts step 11's auto exposure on every 3D camera (after the cameras are spawned).
fn auto_exposure_on_cameras(mut commands: Commands, look: Res<AutoExposureLook>, cams: Query<Entity, crate::MainCam>) {
    let speed = if look.still { 14.0 } else { 3.0 };
    for cam in &cams {
        commands.entity(cam).insert(AutoExposure {
            range: -8.0..=8.0,
            filter: 0.10..=0.95,
            speed_brighten: speed,
            speed_darken: if look.still { speed } else { 2.0 },
            compensation_curve: look.curve.clone(),
            ..default()
        });
    }
}

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        let shader = Shader::from_wgsl(include_str!("terrain.wgsl"), "ngc1980/terrain.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&TERRAIN_SHADER, shader);
        let shader = Shader::from_wgsl(include_str!("sea.wgsl"), "ngc1980/sea.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&SEA_SHADER, shader);
        let shader = Shader::from_wgsl(include_str!("unit.wgsl"), "ngc1980/unit.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&UNIT_SHADER, shader);
        // the noise tile with anisotropic filtering (the JS's tile has none: its detail went to an even grey on a road or
        // a wall seen at a grazing angle; ngc/native-appgfx, a native departure; `NGC_NOISE_ANISO=1` gives the JS's back)
        let mut noise_image = crate::model::image_of(&noise_texture());
        if let bevy::image::ImageSampler::Descriptor(d) = &mut noise_image.sampler {
            d.anisotropy_clamp = std::env::var("NGC_NOISE_ANISO").ok().and_then(|v| v.parse().ok()).unwrap_or(16);
        }
        let noise = app.world_mut().resource_mut::<Assets<Image>>().add(noise_image);
        let kinds = if std::env::var("NGC_UNIT_KINDS").is_ok_and(|v| v == "1") { 1.0 } else { 0.0 };
        // the texture sets (step 7): decoded and put together once
        let t = std::time::Instant::now();
        let lib = crate::matlib::build();
        for (l, m) in crate::matlib::LAYERS.iter().zip(lib.means.iter().zip(&lib.k)) {
            let (mean, k) = m;
            debug!(
                "texture set {}: tile {} m, mean factor {:.3} {:.3} {:.3}, mean occlusion {:.3}, correction {:.3} {:.3} {:.3}, gain {:.3}",
                l.id, l.tile, mean[0], mean[1], mean[2], mean[3], k.x, k.y, k.z, k.w
            );
        }
        let gains: Vec<String> = lib.k.iter().map(|k| format!("{:.2}", k.w)).collect();
        // the ground's set (step 9); below it one-texel arrays, so that the terrain's material has something to bind
        let ground = (self.level >= 9).then(crate::matlib::build_ground);
        let mut ground_params = GroundParams::default();
        if let Some(g) = &ground {
            ground_params.p0.x = 1.0;
            ground_params.k = <[Vec4; GROUND_N]>::try_from(g.k.clone()).expect("the ground set's layers");
        }
        let ground_gains: Vec<String> = ground_params.k.iter().map(|k| format!("{:.2}", k.w)).collect();
        let ground_n = ground.as_ref().map_or(0, |g| g.k.len());
        let (ga, gb) = ground.map_or_else(|| crate::matlib::placeholder(GROUND_N), |g| (g.a, g.b));
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let (mat_a, mat_b) = (images.add(lib.a), images.add(lib.b));
        let _ = GROUND.set(GroundSets { params: ground_params, a: images.add(ga), b: images.add(gb) });
        info!(
            "texture sets: {} + {} layers of {} px decoded and assembled in {:.0} ms (gains {}; the ground's {})",
            crate::matlib::LAYERS.len(),
            ground_n,
            crate::matlib::RES,
            t.elapsed().as_secs_f64() * 1e3,
            gains.join(" "),
            ground_gains.join(" ")
        );
        let _ = UNITS.set(Units {
            on: self.level >= 4,
            world: self.level >= 5,
            noise,
            sets: self.level >= 7,
            mat_a,
            mat_b,
            mat_k: <[Vec4; 7]>::try_from(lib.k).expect("the built world's seven layers"),
            kinds,
            bounce: if self.level >= 15 {
                std::env::var("NGC_BOUNCE").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0)
            } else {
                0.0
            },
            bake: if self.level >= 17 {
                std::env::var("NGC_BAKE").ok().and_then(|v| v.parse().ok()).unwrap_or(0.85)
            } else {
                0.0
            },
            relief: if self.level >= 7 { self.relief } else { 0.0 },
        });
        app.add_plugins((
            MaterialPlugin::<TerrainMaterial>::default(),
            MaterialPlugin::<SeaMaterial>::default(),
            MaterialPlugin::<UnitMaterial>::default(),
        ));
        if self.level >= 11 {
            // step 11: auto exposure. The engine's target is `curve(metered) - metered` stops; the curve below makes
            // that `bias - adapt * (metered - pivot)`.
            app.add_plugins(AutoExposurePlugin);
            // (calibrated from pictures 2026-11-13: the engine meters open daylight grass at about -1.1, the air
            // base's apron with its shadows at -1.75, the view from the Huey's seat at -2.8)
            let mut p = [0.5f32, -1.1, -0.35];
            if let Ok(v) = std::env::var("NGC_AE") {
                for (slot, s) in p.iter_mut().zip(v.split(',')) {
                    if let Ok(x) = s.trim().parse::<f32>() {
                        *slot = x;
                    }
                }
            }
            let [adapt, pivot, bias] = p;
            let at = |x: f32| Vec2::new(x, x + bias - adapt * (x - pivot));
            let curve = AutoExposureCompensationCurve::from_curve(LinearSpline::new([at(-8.0), at(8.0)]))
                .expect("a straight compensation curve");
            let curve = app.world_mut().resource_mut::<Assets<AutoExposureCompensationCurve>>().add(curve);
            info!("auto exposure: adapt {adapt}, pivot {pivot}, bias {bias}");
            app.insert_resource(AutoExposureLook { adapt, pivot, bias, curve, still: self.still });
            app.add_systems(PostStartup, auto_exposure_on_cameras);
        }
        if self.dof > 0.0 {
            app.insert_resource(SightFocus { pupil: 0.003 * self.dof, on: false });
            app.add_systems(PostUpdate, sight_focus);
        }
    }
}

/// The eye down the sights (ngc/native-appgfx): an eye focused on the target sees the rear sight a few centimetres
/// away as a soft blur (the M16A1's carry handle and aperture become a ghost ring) and the front post slightly soft;
/// the world stays sharp. The engine's `DepthOfField` (bevy_post_process-0.19.1 `dof/mod.rs`, Gaussian) blurs each
/// pixel by its circle of confusion `f^2 / (sensor x N) x |d - F| / (d x (F - f))` of the frame's height
/// (`dof.wgsl` `calculate_circle_of_confusion`). For an eye focused at F the blur is the pupil's width over the
/// distance: the same formula with N = f / pupil. The viewmodel is drawn shrunk by `footview::SHRINK` about the eye
/// (its depths are that fraction of the real ones), so the pupil is shrunk with it: the rifle blurs as it would at
/// full size and the world (at its true depths) by that fraction of an eye's blur, which is nothing at a metre.
/// Faded in with the sights' own progress; the component is only on the camera while the sights are coming up.
#[derive(Resource)]
pub struct SightFocus {
    /// the eye's pupil (m): 3 mm in daylight
    pupil: f32,
    on: bool,
}

/// [`SightFocus`] each frame on foot.
fn sight_focus(
    mut commands: Commands,
    mut focus: ResMut<SightFocus>,
    game: Option<NonSendMut<crate::foot::FootGame>>,
    cam: Single<(Entity, &Projection), crate::MainCam>,
) {
    let aim = game.and_then(|mut g| g.aim()).unwrap_or(0.0);
    let (e, proj) = *cam;
    let Projection::Perspective(p) = proj else { return };
    if aim < 0.02 {
        if focus.on {
            commands.entity(e).remove::<bevy::post_process::dof::DepthOfField>();
            focus.on = false;
        }
        return;
    }
    let mut dof = bevy::post_process::dof::DepthOfField { focal_distance: 100.0, max_depth: 1.0e4, ..default() };
    let f = bevy::post_process::dof::calculate_focal_length(dof.sensor_height, p.fov);
    dof.aperture_f_stops = f / (focus.pupil * crate::footview::SHRINK * aim);
    commands.entity(e).insert(dof);
    focus.on = true;
}

/// Step 1 on a camera. `NGC_LOOK_SKIP` in the environment leaves parts of it out by name (`ssao`, `contact`,
/// `temporal`, `grade`, comma-separated): the way a fault in the picture is traced to one of them (twice so far:
/// the black cockpit to the grade, the hatched walls to the occlusion: findings/native.md).
pub fn add_to_camera(cam: &mut EntityCommands) {
    cam.insert(camera());
    let skip = std::env::var("NGC_LOOK_SKIP").unwrap_or_default();
    if skip.contains("ssao") {
        cam.remove::<ScreenSpaceAmbientOcclusion>();
    }
    if skip.contains("contact") {
        cam.remove::<ContactShadows>();
    }
    if skip.contains("temporal") {
        cam.remove::<ShadowFilteringMethod>();
    }
    if skip.contains("grade") {
        cam.remove::<ColorGrading>();
    }
}

/// The renderer's next tier on the camera (ngc/native-appgfx; findings/native-app-gfx.md): what a 2019 frame has
/// that the engine provides.
/// - `blur`: per-object motion blur from the motion vectors the temporal anti-aliasing already has, at this
///   shutter (a fraction of the frame time: 0.5 = 180 degrees; 0 = off). A rotor and the ground in a fast pass blur;
///   what moves with the eye (a cockpit's instruments) has no motion and stays sharp.
/// - `sharpen`: contrast-adaptive sharpening after the temporal anti-aliasing, which softens every texture by
///   blending frames (0 = off, up to 1).
/// - `lens`: a camera lens's darkened corners and a trace of colour fringing towards the edges (0 = off, 1 = a
///   restrained amount; MW2019's filmic chain has both).
pub fn post_to_camera(cam: &mut EntityCommands, blur: f32, sharpen: f32, lens: f32) {
    if lens > 0.0 {
        cam.insert(bevy::post_process::effect_stack::Vignette {
            intensity: (0.3 * lens).min(1.0),
            radius: 0.9,
            smoothness: 3.0,
            ..default()
        });
        cam.insert(bevy::post_process::effect_stack::ChromaticAberration {
            intensity: 0.003 * lens,
            max_samples: 6,
            ..default()
        });
    }
    if blur > 0.0 {
        cam.insert(bevy::post_process::motion_blur::MotionBlur { shutter_angle: blur, samples: 3 });
    }
    if sharpen > 0.0 {
        cam.insert(bevy::anti_alias::contrast_adaptive_sharpening::ContrastAdaptiveSharpening {
            enabled: true,
            sharpening_strength: sharpen.min(1.0),
            denoise: false,
        });
    }
}

/// What step 1 adds to the camera.
fn camera() -> impl Bundle {
    (
        ScreenSpaceAmbientOcclusion { quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High, ..default() },
        // a ray of 0.5 m towards the sun: long enough for a wheel or a skid on the ground. (Measured 2026-11-13: it does
        // not darken the cockpit seen from the seat; the grade did.)
        ContactShadows { length: 0.5, ..default() },
        ShadowFilteringMethod::Temporal,
        ColorGrading {
            global: ColorGradingGlobal { post_saturation: 0.94, ..default() },
            // (No contrast on the shadows: the engine's sectional contrast is `0.5 + (c - 0.5) * contrast` on the
            // linear colour, so anything above 1 sends every colour darker than 0.5 * (1 - 1 / contrast) to black.
            // At 1.04, as this was until 2026-11-13, that is everything under 0.019: a cockpit's whole interior.)
            shadows: ColorGradingSection { saturation: 0.92, ..default() },
            midtones: ColorGradingSection { contrast: 1.06, ..default() },
            highlights: ColorGradingSection { saturation: 0.94, ..default() },
        },
    )
}
