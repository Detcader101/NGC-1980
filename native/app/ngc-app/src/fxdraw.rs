//! The effects on screen: ngc-fx's simulation (game/js/fx.js, renderkit/gamefx.js) stepped once a frame and all of
//! its draw lists drawn.
//!
//! **For other modules** (the war, the weapons): spawn through [`Effects::spawn`], which hands the closure the
//! simulation, the effects' own dice and main.js's ground ([`FxHost`]); or, holding your own dice, use `effects.fx`
//! with `&FxHost(&ground)`. fxdraw.rs steps and draws whatever was spawned the same frame (register before
//! [`step`]). Nothing else is needed: a flash or a fire lights the smoke and the ground round it by itself (the
//! lights are gathered from the pools, see [`lights`]).
//!
//! What is drawn, and where:
//! - the two soft-particle pools: `mix` (smoke, dust, spray, the fireballs' hot puffs) lit as translucent balls, `add`
//!   (flames, sparks, flashes) added as light; quads turned to the camera, through `puff.wgsl` (fxlook.js `MIX_FS`
//!   / `ADD_FS`);
//! - the RenderKit's GPU emitters (gamefx.js, `fx.rk`): the rotor wash's ring of billows, the burning wrecks' flame and
//!   ember slots and the explosions' spark bursts, from `ngc_fx::effects`'s transcription of their vertex shader, run
//!   here on the CPU (a slot has 18 to 64 particles); the flames torn by effects.js's turbulence in puff.wgsl;
//! - the streaks (fxlook.js `Streaks`: tracers, muzzle flashes, ricochets, burning fragments) as quads stretched from
//!   tail to head, with fxlook.js's computed atlas;
//! - the lights of flashes, fireballs and fires: the hottest clusters of the pools, four at most, light the smoke
//!   (puff.wgsl) and the ground and units (engine point lights, no shadows);
//! - the debris, the brass and the decals: fxdecal.rs.
//!
//! **Departures from the JS:** point sprites become quads (the JS caps a sprite at 500 px; a quad has no cap); the
//! lit particles are sorted by depth each frame (the JS draws them in pool order); the textures are computed, not
//! drawn on a canvas (the same gradients and seeds, not the same bytes); the GPU slots fade between 2 and 4 km from
//! the camera, not at the JS's 250 m fog (the native world is drawn to the horizon); fast sparks (the burst slots'
//! and the additive pool's) are drawn as short streaks along their velocity, not as dots; flashes and fires light
//! what is round them (the JS lights nothing).

use crate::huey::{Flight, Ground};
use bevy::asset::{RenderAssetUsages, uuid_handle};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::{Shader, ShaderRef};
use ngc_core::dice::Dice;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_fx::effects::{self, Kind, ParticleSystem};
use ngc_fx::gamefx::Sys;
use ngc_fx::{BURST_SLOTS, FIRE_SLOTS, Fx, Host, Pool, Rotor, rotor_wash};

/// The sprites' shader, compiled into the program.
const PUFF_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e0006");

/// The GPU slots (fire, embers, spark bursts) fade out between these distances from the camera (m): gamefx.js's
/// `distFade` with the game's fog, which the native world does not have at the JS's 250 m.
pub const SLOT_NEAR: f64 = 2000.0;
pub const SLOT_FAR: f64 = 4000.0;

/// The lights gathered from the pools each frame (puff.wgsl's arrays have this size).
pub const LIGHTS: usize = 4;

/// The sprites' uniform: the mode and the lights of flashes and fires near the smoke.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct PuffUniform {
    /// x: 0 = the lit pool (smoke, dust, spray), 1 = the additive pool (flames, sparks, flashes), 2 = the streaks
    pub p0: Vec4,
    /// the lights: world position and the radius below which they do not grow (m)
    pub lp: [Vec4; LIGHTS],
    /// the lights: linear colour times luminous power (lm, as the engine's point lights take it); 0 = off
    pub lc: [Vec4; LIGHTS],
}

/// The material of one sprite layer: its texture, its mode, the lights.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct PuffMaterial {
    #[uniform(0)]
    pub u: PuffUniform,
    #[texture(1)]
    #[sampler(2)]
    pub map: Handle<Image>,
}

impl Material for PuffMaterial {
    fn fragment_shader() -> ShaderRef {
        PUFF_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        // (Add: puff.wgsl returns the colour times its alpha, with alpha 0: the premultiplied blend then adds it)
        if self.u.p0.x > 0.5 { AlphaMode::Add } else { AlphaMode::Blend }
    }
}

/// Registers the sprites' and the decals' materials, the effects' systems after `init` and `draw`, and the
/// `--fxtest` driver (fxtest.rs).
pub struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        let shader = Shader::from_wgsl(include_str!("puff.wgsl"), "ngc1980/puff.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&PUFF_SHADER, shader);
        app.add_plugins(MaterialPlugin::<PuffMaterial>::default());
        crate::fxdecal::register(app);
        crate::fxtest::menu(app);
        app.add_systems(
            Startup,
            (crate::fxdecal::init, crate::fxtest::init).chain().after(init).run_if(resource_exists::<Effects>),
        );
        app.add_systems(
            Update,
            (
                crate::fxtest::fire
                    .before(step)
                    .after(crate::fly_camera)
                    .run_if(resource_exists::<crate::fxtest::FxTest>),
                (lights, crate::fxdecal::draw).chain().after(draw).run_if(resource_exists::<Effects>),
            ),
        );
    }
}

/// The simulation and what it is drawn with.
#[derive(Resource)]
pub struct Effects {
    pub fx: Fx,
    dice: Mulberry32,
    /// main.js `Z.washT`: the clock of the wash's rings on water
    wash_t: f64,
    mix: Handle<Mesh>,
    add: Handle<Mesh>,
    streak: Handle<Mesh>,
    mats: [Handle<PuffMaterial>; 3],
    /// gamefx.js's rotor-wash emitters (the RenderKit's GPU systems), over land and over water
    wash_dust: ParticleSystem,
    wash_spray: ParticleSystem,
    /// gamefx.js's fire, ember and spark-burst slots (the same seeds as the JS's)
    fires: Vec<ParticleSystem>,
    embers: Vec<ParticleSystem>,
    bursts: Vec<ParticleSystem>,
    /// the engine's lights of flashes and fires (fxdraw.rs moves them each frame)
    point_lights: Vec<Entity>,
    /// the sprite layers (lit, additive, streaks) were empty at the last frame
    empty: [bool; 3],
    /// a test run steps the effects by this many seconds a frame (fxtest.rs: the same picture at every frame rate)
    pub fixed_dt: Option<f64>,
    /// `NGC_FX_JS=1`: every departure from the JS's look turned off, for comparison (findings/native-app-fx.md,
    /// "Native departures"); what the engine itself forces (quads, the sun's light, the exposure) stays
    pub js: bool,
    /// the wash ring's billows drawn at the last frame
    pub ring: usize,
    /// particles alive at the last frame (`mix`, `add`), for the report
    pub live: (usize, usize),
    /// the most there have been
    pub most: (usize, usize),
    /// at the last frame: streaks, GPU slots shown (fires, bursts), lights lit
    pub shown: (usize, usize, usize, usize),
    /// a line of the `--fxtest` driver for the report
    pub note: String,
    /// the rounds other modules handed in for this frame ([`Effects::push_round`]): drawn with the simulation's
    /// streaks, then cleared
    rounds: Vec<Streak>,
    /// rounds drawn at the last frame (of `shown.0`), the most at once
    pub rounds_shown: (usize, usize),
    /// the pools' live counts after the last step: particles above them were spawned since (`far_floor`)
    seen: (usize, usize),
    /// particles enlarged by `far_floor` since the start, and the largest factor
    pub floored: (usize, f32),
}

impl Effects {
    /// For the report of a `--shot` run.
    pub fn summary(&self) -> String {
        let fx = &self.fx;
        format!(
            "effects: {} smoke / dust / spray particles and {} flame / spark particles alive (the most: {}, {}); {} billows of the wash's ring\n\
             effects: {} streaks, {} fire slots and {} spark bursts shown, {} lights; {} emitters; {} debris, {} brass; {} scorch and {} water decals\n\
             effects: {} rounds' streaks handed in (the most {}); {} far particles enlarged to be seen (at most x{:.1})\n{}",
            self.live.0,
            self.live.1,
            self.most.0,
            self.most.1,
            self.ring,
            self.shown.0,
            self.shown.1,
            self.shown.2,
            self.shown.3,
            fx.emitters.len(),
            fx.debris.count,
            fx.casings.as_ref().map_or(0, |c| c.count),
            fx.scorch.n,
            fx.water.n,
            self.rounds_shown.0,
            self.rounds_shown.1,
            self.floored.0,
            self.floored.1,
            self.note
        ) + &fires_line(fx)
    }

    /// Spawns into the effects: `f` is given the simulation, the effects' own dice and main.js's ground. This is
    /// the one way in for other modules (the war, the weapons):
    ///
    /// ```ignore
    /// effects.spawn(&ground, |fx, d, host| fx.explode(d, host, x, y, z, 2.4, &ExplodeOpts::default()));
    /// ```
    pub fn spawn<R>(&mut self, ground: &Ground, f: impl FnOnce(&mut Fx, &mut dyn Dice, &dyn Host) -> R) -> R {
        let host = FxHost(ground);
        f(&mut self.fx, &mut self.dice, &host)
    }

    /// **The one way a round is drawn** (the war's, warfire.rs; the player's real rounds, shotsdraw.rs; ngc-fx's own
    /// tracers go the same way): a streak with its head at `head`, `len` metres back along `dir`, in `col` (a
    /// display colour and its alpha; the core goes white-hot, the glow keeps the colour), `w` metres wide. Drawn
    /// this frame only: call it every frame the round flies, before [`draw`]. The streak is held at least
    /// [`STREAK_PX`] pixels wide at any range and, seen end-on (from the gun, from behind), at least [`DOT_PX`]
    /// pixels long, so that a far round reads as a thin line or a bright point, never flickers out.
    pub fn push_streak(&mut self, head: Vec3, dir: Vec3, len: f32, col: [f32; 4], w: f32) {
        let dir = dir.normalize_or(Vec3::NEG_Z);
        self.rounds.push(Streak { head, d: dir * len.max(0.01), tile: 0.0, col, w });
    }
}

/// A streak is drawn at least this many pixels wide. Narrower, the engine's temporal anti-aliasing erases a streak
/// that lives one frame in one place (a tracer): it clamps the history to the 3 x 3 neighbourhood of each pixel, and a
/// line under three pixels has the background in every neighbourhood, so only a tenth of it survives (a9-tracer400 at
/// 2.5 px: 30 tracers at 400 m drawn, none seen). At 4.5 px its middle pixels see only the line.
pub const STREAK_PX: f32 = 4.5;
/// A streak seen end-on is drawn at least this many pixels long: a bright point, not a sliver (as wide as
/// [`STREAK_PX`], for the same reason).
pub const DOT_PX: f32 = 4.5;

/// For the report: where the burning emitters are (a picture of a fire in the war is aimed by it).
fn fires_line(fx: &Fx) -> String {
    let burning: Vec<String> = fx
        .emitters
        .iter()
        .filter(|e| !e.chimney && e.t > 0.0)
        .take(6)
        .map(|e| format!("{:.0},{:.1},{:.0} ({:.0} s, size {:.1})", e.x, e.y, e.z, e.t, e.s))
        .collect();
    if burning.is_empty() { String::new() } else { format!("effects: burning at {}\n", burning.join("; ")) }
}

/// main.js's ground as the effects ask for it: `createFx(zScene, { groundY, isWater, normalAt })` over the
/// program's `SimZone`. Public: a module that keeps its own dice spawns with `&FxHost(&ground)`.
pub struct FxHost<'a>(pub &'a Ground);

impl FxHost<'_> {
    fn h(&self, x: f64, z: f64) -> f64 {
        self.0.0.lock().map(|mut zone| zone.exact(x, z)).unwrap_or(0.0)
    }
}

impl Host for FxHost<'_> {
    /// main.js `createFx(zScene, { groundY: (x, z) => Math.max(terrainH(x, z), 0), ... })`
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.h(x, z).max(0.0)
    }
    /// main.js `isWater`: `terrainH(x, z) <= 0`
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.h(x, z) <= 0.0
    }
    /// main.js `normalAt`: up over water, else the ground's slope over 3 m
    fn normal_at(&self, x: f64, z: f64) -> Vector3 {
        if self.is_water(x, z) {
            return Vector3::new(0.0, 1.0, 0.0);
        }
        let e = 1.5;
        Vector3::new(self.h(x - e, z) - self.h(x + e, z), 2.0 * e, self.h(x, z - e) - self.h(x, z + e)).normalize()
    }
}

/// A radial gradient's alpha at `d` (0 at the centre, 1 at the radius) through stops of (offset, alpha), as a
/// canvas gradient gives it.
fn gradient(d: f32, stops: &[(f32, f32)]) -> f32 {
    let d = d.clamp(0.0, 1.0);
    for w in stops.windows(2) {
        let ((o0, a0), (o1, a1)) = (w[0], w[1]);
        if d <= o1 {
            return a0 + (a1 - a0) * ((d - o0) / (o1 - o0).max(1e-6)).clamp(0.0, 1.0);
        }
    }
    stops.last().map_or(0.0, |s| s.1)
}

pub(crate) fn rgba_image(w: usize, h: usize, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn coverage_image(side: usize, alpha: impl Fn(f32, f32) -> f32) -> Image {
    let mut data = vec![255u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let a = alpha(x as f32 + 0.5, y as f32 + 0.5);
            data[(y * side + x) * 4 + 3] = (a.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
        }
    }
    rgba_image(side, side, data)
}

/// fx.js `softTex`: a soft round dot (the additive pool's sprite).
fn soft_tex() -> Image {
    let s = 64.0;
    coverage_image(64, |x, y| {
        let d = ((x - s / 2.0).powi(2) + (y - s / 2.0).powi(2)).sqrt() / (s / 2.0);
        gradient(d, &[(0.0, 1.0), (0.35, 0.65), (1.0, 0.0)])
    })
}

/// fx.js `puffTexRK`: twelve overlapping soft blobs inside a soft disc (the lit pool's sprite): no lump is cut by
/// the sprite's edge and the coverage is even round the centre.
fn puff_tex() -> Image {
    let s = 128.0f32;
    let mut seed: u64 = 11;
    let mut r = move || {
        seed = (seed * 16807) % 2_147_483_647;
        seed as f32 / 2_147_483_647.0
    };
    let blobs: Vec<(f32, f32, f32)> = (0..12)
        .map(|_| {
            let a = r() * 6.283;
            let d = r().sqrt() * s * 0.22;
            (s / 2.0 + a.cos() * d, s / 2.0 + a.sin() * d, s * (0.14 + r() * 0.14))
        })
        .collect();
    coverage_image(128, |x, y| {
        // each blob drawn over the last (source-over on white: the alphas compound)
        let mut a = 0.0f32;
        for &(cx, cy, rr) in &blobs {
            let d = ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / rr;
            let b = gradient(d, &[(0.0, 0.5), (1.0, 0.0)]);
            a = b + a * (1.0 - b);
        }
        // destination-in: the soft disc's envelope
        let d = ((x - s / 2.0).powi(2) + (y - s / 2.0).powi(2)).sqrt() / (s / 2.0);
        a * gradient(d, &[(0.0, 1.0), (0.55, 1.0), (1.0, 0.0)])
    })
}

/// fxlook.js `streakAtlas()`: 512 x 128, two tiles. Left: the streak (u 0 tail .. 1 head: a thin white-hot core in
/// red, a wider soft glow in alpha, bright at the head, fading to the tail). Right: the star of a muzzle flash (a soft
/// disc with six spikes). The JS computes it pixel by pixel; so does this, the same formulas.
fn streak_atlas() -> Image {
    let (w, h) = (512usize, 128usize);
    let mut data = vec![255u8; w * h * 4];
    for j in 0..h {
        for i in 0..w {
            let k = (j * w + i) * 4;
            let dy = (j as f64 - h as f64 / 2.0) / (h as f64 / 2.0);
            let (r, a);
            if i < w / 2 {
                let u = i as f64 / (w as f64 / 2.0 - 1.0);
                let along = u.powf(1.6) * (1.0 - (((u - 0.9) / 0.1).max(0.0)).powi(2));
                let core = (-(dy * dy) * 140.0).exp();
                let glow = (-(dy * dy) * 7.0).exp();
                r = core * along;
                a = ((glow * 0.55 + core) * along).min(1.0);
            } else {
                let u = (i as f64 - w as f64 / 2.0) / (w as f64 / 2.0 - 1.0) * 2.0 - 1.0;
                let rr = u.hypot(dy);
                let an = dy.atan2(u);
                let spikes = (an * 3.0).cos().abs().powi(14) * (-rr * 3.0).exp()
                    + (an * 2.0 + 0.4).sin().abs().powi(24) * (-rr * 4.0).exp() * 0.6;
                let disc = (-rr * rr * 18.0).exp();
                r = (disc * 1.2).min(1.0);
                a = (disc + spikes * 0.9 + (-rr * rr * 5.0).exp() * 0.25).min(1.0);
            }
            data[k] = (255.0 * r.clamp(0.0, 1.0)).round() as u8;
            data[k + 3] = (255.0 * a.clamp(0.0, 1.0)).round() as u8;
        }
    }
    rgba_image(w, h, data)
}

/// A mesh with nothing to show (one quad of no size): what a layer's entity holds when it has nothing.
pub(crate) fn empty_mesh() -> Mesh {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    fill(&mut mesh, &[[0.0; 3]; 4], &[[0.0; 2]; 4], &[[0.0; 2]; 4], &[[0.0; 4]; 4], vec![0, 1, 2, 0, 2, 3]);
    mesh
}

fn fill(mesh: &mut Mesh, pos: &[[f32; 3]], uv: &[[f32; 2]], uv1: &[[f32; 2]], col: &[[f32; 4]], idx: Vec<u32>) {
    mesh.remove_attribute(Mesh::ATTRIBUTE_NORMAL);
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv1.to_vec());
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col.to_vec());
    mesh.insert_indices(Indices::U32(idx));
}

/// Makes the simulation and the sprite layers' entities. Runs once, after the world is spawned.
pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<PuffMaterial>>,
) {
    let (mix, add, streak) = (meshes.add(empty_mesh()), meshes.add(empty_mesh()), meshes.add(empty_mesh()));
    let js = std::env::var("NGC_FX_JS").is_ok_and(|v| v == "1");
    let mat = |mode: f32, map: Handle<Image>| PuffMaterial {
        u: PuffUniform { p0: Vec4::new(mode, if js { 1.0 } else { 0.0 }, 0.0, 0.0), ..default() },
        map,
    };
    let mats = [
        materials.add(mat(0.0, images.add(puff_tex()))),
        materials.add(mat(1.0, images.add(soft_tex()))),
        materials.add(mat(2.0, images.add(streak_atlas()))),
    ];
    for (mesh, material) in [(&mix, &mats[0]), (&add, &mats[1]), (&streak, &mats[2])] {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::IDENTITY,
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
    let point_lights = (0..LIGHTS)
        .map(|_| {
            commands
                .spawn((
                    PointLight { intensity: 0.0, range: 20.0, radius: 1.0, shadow_maps_enabled: false, ..default() },
                    Transform::IDENTITY,
                    Visibility::Hidden,
                ))
                .id()
        })
        .collect();
    commands.insert_resource(Effects {
        // the RenderKit build's effects (the game's default), full motion
        fx: Fx::new(true, false),
        dice: Mulberry32::new(0x1980_0f0c),
        wash_t: 0.0,
        mix,
        add,
        streak,
        mats,
        wash_dust: effects::wash_dust(),
        wash_spray: effects::wash_spray(),
        fires: (0..FIRE_SLOTS).map(effects::fire_slot).collect(),
        embers: (0..FIRE_SLOTS).map(effects::embers_slot).collect(),
        bursts: (0..BURST_SLOTS).map(effects::burst_slot).collect(),
        point_lights,
        empty: [false; 3],
        fixed_dt: None,
        js,
        ring: 0,
        live: (0, 0),
        most: (0, 0),
        shown: (0, 0, 0, 0),
        note: String::new(),
        rounds: Vec::new(),
        rounds_shown: (0, 0),
        seen: (0, 0),
        floored: (0, 1.0),
    });
}

/// One frame of the effects: the camera for the GPU slots, the flown Huey's wash, then the simulation.
pub fn step(
    time: Res<Time>,
    ground: Res<Ground>,
    flight: Option<Res<Flight>>,
    cam: Single<(&Transform, &Projection), crate::MainCam>,
    windows: Query<&Window>,
    mut effects: ResMut<Effects>,
) {
    let dt = effects.fixed_dt.unwrap_or_else(|| time.delta_secs_f64().min(0.1));
    let js = effects.js;
    let Effects { fx, dice, wash_t, live, most, seen, floored, .. } = &mut *effects;
    let (cam, proj) = *cam;
    let eye = Vector3::new(cam.translation.x as f64, cam.translation.y as f64, cam.translation.z as f64);
    // what was spawned since the last step (the war's, the weapons', fxtest's), far away: held to a size that can be
    // seen (far_floor)
    if !js {
        let fov = if let Projection::Perspective(p) = proj { p.fov } else { 1.0 };
        let height = windows.iter().next().map_or(1080.0, |w| w.resolution.height());
        let px = 2.0 * (fov * 0.5).tan() / height.max(1.0);
        let e = cam.translation;
        for (pool, from, min_px) in [(&mut fx.mix, seen.0, FAR_SMOKE_PX), (&mut fx.add, seen.1, FAR_GLOW_PX)] {
            for i in from..pool.n {
                let k = far_floor(pool, i, e, px * min_px);
                if k > 1.0 {
                    floored.0 += 1;
                    floored.1 = floored.1.max(k);
                }
            }
        }
    }
    // main.js: `fx.setView(zCam, ...)` and the listener (near explosions shake)
    fx.set_view(eye, SLOT_NEAR, SLOT_FAR);
    fx.ear = eye;
    let host = FxHost(&ground);
    if let Some(flight) = flight {
        let h = &flight.sim;
        // main.js updateHeli: after the physics step, while she is alive
        rotor_wash(
            fx,
            dice,
            &host,
            Rotor { x: h.pos.x, z: h.pos.z, agl: h.agl, rpm: h.rpm(), thrust: h.thrust },
            dt,
            wash_t,
        );
    }
    fx.update(dice, &host, dt);
    *live = (fx.mix.n, fx.add.n);
    *seen = *live;
    *most = (most.0.max(live.0), most.1.max(live.1));
}

/// A fresh smoke or dust particle grows to at least this many pixels across (`far_floor`).
pub const FAR_SMOKE_PX: f32 = 16.0;
/// A fresh flash, flame or spark grows to at least this many pixels across.
pub const FAR_GLOW_PX: f32 = 7.0;

/// A particle spawned far away is enlarged so that its full size (`s1`) is at least `min` metres per metre of distance
/// (`FAR_SMOKE_PX` / `FAR_GLOW_PX` pixels): the dust of a round striking 600 m out, sized by the JS for its 135 m
/// rounds, would be a pixel or two and its flash nothing; held to that size, a burst walking onto a target at 600 m
/// is seen from the door. Close up nothing changes (a strike's dust, 2 m, is 20 px across at 100 m at 1080p), so the
/// effect never turns into a cartoon in front of the player. Its alpha grows by the square root of the factor (to 0.85
/// at most): the tan dust of a strike at 600 m against grass was there but too thin to see (a4-door).
/// Not in the JS (NGC_FX_JS=1: off). Returns the factor.
fn far_floor(pool: &mut Pool, i: usize, eye: Vec3, min: f32) -> f32 {
    let p = Vec3::new(pool.p[i * 3], pool.p[i * 3 + 1], pool.p[i * 3 + 2]);
    let want = min * (p - eye).length();
    let full = pool.s0[i].max(pool.s1[i]);
    if full <= 0.0 || full >= want {
        return 1.0;
    }
    let k = (want / full).min(8.0);
    pool.s0[i] *= k;
    pool.s1[i] *= k;
    pool.size[i] *= k;
    pool.a[i] = pool.a[i].max((pool.a[i] * k.sqrt()).min(0.85));
    k
}

/// One thing to draw: a quad turned to the camera.
struct Sprite {
    p: Vec3,
    /// the quad's half width and half height (m) and its roll about the line of sight (rad)
    half: Vec2,
    roll: f32,
    /// the colour as puff.wgsl takes it (a display value) and the alpha
    col: [f32; 4],
    /// the lit pool: the particle's heat (0..1). The additive layer: 0 = the pool's soft dot; 1 + age = an emitter's
    /// particle (effects.js's round shape); 2 + seed * 1000 (whole) + age = a flame (the shape torn by turbulence)
    heat: f32,
    /// the lit pool: the particle's own seed (0..1, steady over its life) and its age (0 born .. 1 dead), for the
    /// billows puff.wgsl tears its edge into (carried in the vertex normal: `seed_normal`)
    seed: f32,
    age: f32,
}

/// A puff's seed and age as a unit vector (the vertex normal, which the engine passes to the fragment normalised):
/// the seed as the angle about z, the age as the elevation (puff.wgsl decodes both).
fn seed_normal(seed: f32, age: f32) -> [f32; 3] {
    let (th, ph) = (seed.fract() * std::f32::consts::TAU, (age.clamp(0.0, 1.0) * 2.0 - 1.0) * 1.2);
    [th.cos() * ph.cos(), th.sin() * ph.cos(), ph.sin()]
}

/// A steady seed for a pool particle (its slot moves when another dies): a hash of what it was born with.
fn pool_seed(pool: &Pool, i: usize) -> f32 {
    let h = (pool.l[i] * 12.9898 + pool.s0[i] * 78.233 + pool.s1[i] * 37.719).sin() * 43758.547;
    h.fract().abs()
}

/// One streak: a quad from tail to head turned about its axis to the eye (fxlook.js `SVS`), or a star facing it.
struct Streak {
    head: Vec3,
    /// head minus tail (m)
    d: Vec3,
    /// 0 streak, 1 star
    tile: f32,
    col: [f32; 4],
    w: f32,
}

/// A pool's live particles; with `streaks`, the additive pool's fast small sparks go there instead, as short
/// streaks along their velocity (the JS draws them as dots).
fn pool_sprites(pool: &Pool, out: &mut Vec<Sprite>, mut streaks: Option<&mut Vec<Streak>>, js: bool) {
    let d = pool.draw();
    for i in 0..d.n {
        let p = Vec3::new(d.p[i * 3], d.p[i * 3 + 1], d.p[i * 3 + 2]);
        let mut col = [d.col[i * 4], d.col[i * 4 + 1], d.col[i * 4 + 2], d.col[i * 4 + 3]];
        if !js && !pool.additive && d.heat[i] <= 0.0 {
            col = soot_ages(col, 1.0 - pool.life[i] / pool.l[i].max(1e-6));
        }
        if let Some(st) = streaks.as_deref_mut()
            && pool.s1[i] < 0.5
        {
            let v = Vec3::new(pool.v[i * 3], pool.v[i * 3 + 1], pool.v[i * 3 + 2]);
            let sp = v.length();
            if sp > 4.0 {
                // what the eye keeps of a spark: about 1/25 s of its flight
                st.push(Streak { head: p, d: v * (0.04f32).min(1.5 / sp), tile: 0.0, col, w: d.size[i] * 0.9 });
                continue;
            }
        }
        let age = 1.0 - pool.life[i] / pool.l[i].max(1e-6);
        out.push(Sprite {
            p,
            half: Vec2::splat(d.size[i] * 0.5),
            roll: 0.0,
            col,
            heat: d.heat[i],
            seed: pool_seed(pool, i),
            age,
        });
    }
}

/// Dark smoke greys and thins as it ages (t 0 at birth, 1 at death): the soot of a burning wreck or a shell's column
/// spreads and dilutes as it rises, so the column is black only near its source and grey and translucent higher up
/// (toward 0.46 by 1.2 sqrt(t), alpha down by half at the end).
/// Not in the JS (its soot keeps its colour to the end: an opaque black column against the sky, a look held back
/// before). Smoke lighter than 0.45 (dust, spray, white smoke) is left as the JS gives it.
///
/// The colour by its source: the JS tints its explosions' smoke brown (blue at 0.78 to 0.9 of red); soot from burning
/// fuel and high explosive is a neutral black that greys as it thins, so that tint is taken down to a fifth of it, and
/// its darkness held at 0.2 (display)
/// (the dust, tan, is lighter than 0.45 and keeps its own: brown means dust, black means fire).
fn soot_ages(col: [f32; 4], t: f32) -> [f32; 4] {
    let lum = col[0].max(col[1]).max(col[2]);
    if lum >= 0.45 {
        return col;
    }
    // (and no darker than 0.2: the JS's 0.08 is 0.004 linear, blacker than soot is; at 0.2 a black column's sunlit side
    // greys and its shaded side stays dark, a8-wreck)
    let avg = ((col[0] + col[1] + col[2]) / 3.0).max(0.2);
    let col = [avg + (col[0] - avg) * 0.2, avg + (col[1] - avg) * 0.2, avg + (col[2] - avg) * 0.2, col[3]];
    let t = t.clamp(0.0, 1.0);
    // (all the way for soot darker than 0.3, less up to 0.45)
    let dark = 1.0 - ((lum - 0.3) / 0.15).clamp(0.0, 1.0);
    let k = (1.2 * t.sqrt()).min(1.0) * dark;
    let grey = [0.46, 0.45, 0.43];
    [
        col[0] + (grey[0] - col[0]) * k,
        col[1] + (grey[1] - col[1]) * k,
        col[2] + (grey[2] - col[2]) * k,
        col[3] * (1.0 - 0.5 * t * dark),
    ]
}

/// The burning wrecks' flame slots are drawn at this share of the JS's colour: at full, their 28 overlapping additive
/// flames (the tint doubled, as effects.js doubles fire) burn white in the engine's tone map.
const FLAME: f64 = 0.45;

/// The tint is linear; puff.wgsl takes display values.
fn disp(v: f64) -> f32 {
    (v.max(0.0) as f32).powf(1.0 / 2.2)
}

/// How the additive layer draws an emitter's particles.
#[derive(Clone, Copy, PartialEq)]
enum SysLook {
    /// the lit pool's ball (the wash): the size as the wash was first drawn (see `wash`)
    Wash,
    /// an additive round particle (effects.js `shape`), torn by turbulence when it is a flame
    Glow,
    /// a fast spark: a streak along its velocity
    Spark,
}

/// One of the RenderKit's emitter systems at this frame (renderkit/effects.js `createParticleSystem`, whose motion
/// lives in its vertex shader): every particle's place, size, roll, tint and alpha from `ngc_fx::effects`'s
/// transcription of that shader, worked out here on the CPU.
///
/// The JS's quad is `PlaneGeometry(1, 1)` (corners at +-0.5) times `rkSize` (the state's `size` uniform) times the
/// growth, added in view space: the mesh's scale moves the particles' centres, not their size. The wash was drawn
/// before this pass with the system's own size as the half width (twice the JS's size) and is kept so (`Wash`).
fn system_sprites(
    sys: &ParticleSystem,
    state: &Sys,
    how: SysLook,
    out: &mut Vec<Sprite>,
    st: &mut Vec<Streak>,
    js: bool,
) {
    if !state.visible {
        return;
    }
    let at = Vec3::new(state.pos[0] as f32, state.pos[1] as f32, state.pos[2] as f32);
    let scale = state.scale as f32;
    let flame = matches!(sys.kind, Kind::Smoke | Kind::Dust | Kind::Fire);
    for i in 0..sys.count {
        let (c, age) = effects::motion(sys, i, state.time);
        let (w, h, roll) = effects::quad(sys, i, age);
        let (alpha, tint) = effects::look(sys, age);
        // the uniform `rkOpacity` is the state's, not the system's own
        let a = (alpha / sys.opacity.max(1e-6) * state.opacity) as f32;
        if a < 0.004 {
            continue;
        }
        let p = at + Vec3::new(c[0] as f32, c[1] as f32, c[2] as f32) * scale;
        let col = [disp(tint[0]), disp(tint[1]), disp(tint[2]), a];
        match how {
            SysLook::Wash => out.push(Sprite {
                p,
                half: Vec2::new(w as f32, h as f32) * scale,
                roll: roll as f32,
                col,
                heat: 0.0,
                seed: sys.seed[i * 2],
                age: age as f32,
            }),
            SysLook::Glow => {
                let f = if flame && !js { FLAME } else { 1.0 };
                let col = [disp(tint[0] * f), disp(tint[1] * f), disp(tint[2] * f), a];
                let k = (state.size / sys.size) as f32 * 0.5;
                let seed = (sys.seed[i * 2 + 1] * 1000.0).floor();
                let age = (age as f32).min(0.999);
                out.push(Sprite {
                    p,
                    half: Vec2::new(w as f32, h as f32) * k,
                    roll: roll as f32,
                    col,
                    heat: if flame { 2.0 + seed + age } else { 1.0 + age },
                    seed: 0.0,
                    age: 0.0,
                });
            }
            SysLook::Spark => {
                // the velocity at this age: rkVelocity + gravity * t (the vertex shader's motion, differentiated)
                let t = age * sys.life;
                let v = Vec3::new(
                    sys.velocity[i * 3],
                    (sys.velocity[i * 3 + 1] as f64 + sys.gravity * t) as f32,
                    sys.velocity[i * 3 + 2],
                ) * scale;
                let sp = v.length().max(1e-3);
                let len = (sp * 0.04).clamp(0.05, 1.5);
                st.push(Streak { head: p, d: v / sp * len, tile: 0.0, col, w: state.size as f32 * 0.9 });
            }
        }
    }
}

/// The sprites as one mesh of quads turned to the camera; far to near when `sort` (the lit pool: an additive layer
/// needs no order).
fn sprite_mesh(mut sprites: Vec<Sprite>, sort: bool, mesh: &mut Mesh, eye: Vec3, right: Vec3, up: Vec3, fwd: Vec3) {
    if sprites.is_empty() {
        *mesh = empty_mesh();
        return;
    }
    if sort {
        sprites.sort_by(|a, b| (b.p - eye).dot(fwd).total_cmp(&(a.p - eye).dot(fwd)));
    }
    let n = sprites.len();
    let (mut pos, mut uv, mut uv1, mut col) =
        (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4));
    let mut idx = Vec::with_capacity(n * 6);
    let mut nrm = Vec::with_capacity(n * 4);
    for (k, s) in sprites.iter().enumerate() {
        let (sn, cs) = s.roll.sin_cos();
        let sd = seed_normal(s.seed, s.age);
        nrm.extend_from_slice(&[sd; 4]);
        // corners in the JS's point coordinates: (0, 0) top left, y down
        for (cx, cy) in [(0.0f32, 0.0f32), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let (qx, qy) = ((cx * 2.0 - 1.0) * s.half.x, (1.0 - cy * 2.0) * s.half.y);
            pos.push((s.p + right * (qx * cs - qy * sn) + up * (qx * sn + qy * cs)).to_array());
            uv.push([cx, cy]);
            // the heat (or the emitter code), and the size the shader fades by against the scene and the camera
            uv1.push([s.heat, s.half.x.max(s.half.y) * 2.0]);
            col.push(s.col);
        }
        let b = (k * 4) as u32;
        idx.extend_from_slice(&[b, b + 2, b + 1, b, b + 3, b + 2]);
    }
    fill(mesh, &pos, &uv, &uv1, &col, idx);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
}

/// fxlook.js `SVS` on the CPU: a streak's quad runs from the tail (u 0) to the head (u 1), turned about its axis to
/// face the eye; a star is a square facing the eye. The atlas coordinates are written straight into the UVs.
/// `px`: metres per pixel per metre of distance (0 = as the JS: a tracer narrower than a pixel at range flickers out
/// of sight). A streak or star narrower than [`STREAK_PX`] is drawn that wide, its alpha cut by the fourth root of
/// the widening, its profile sampled at the core (so a far tracer reads as a thin bar of light, not a blaze); a streak whose length across the line of
/// sight is under [`DOT_PX`] (seen end-on) is laid across the view that long, a bright point.
fn streak_mesh(streaks: &[Streak], mesh: &mut Mesh, eye: Vec3, cam_up: Vec3, px: f32) {
    if streaks.is_empty() {
        *mesh = empty_mesh();
        return;
    }
    let n = streaks.len();
    let (mut pos, mut uv, mut uv1, mut col) =
        (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4));
    let mut idx = Vec::with_capacity(n * 6);
    for (k, s) in streaks.iter().enumerate() {
        let view = (eye - s.head).normalize_or(Vec3::Y);
        let (mut w, mut c) = (s.w, s.col);
        let dist = (s.head - eye).length();
        let wmin = px * STREAK_PX * dist;
        // how far it was widened (0 not .. 1): puff.wgsl draws a widened streak as its core, a solid bar
        let mut widened = 0.0;
        if w < wmin {
            // (a tracer is a point of light: its brightness is not spread over the widening as a surface's would be)
            c[3] *= (w / wmin).powf(0.25);
            widened = 1.0 - w / wmin;
            w = wmin;
        }
        // seen end-on, the streak's length across the view shrinks to nothing: lay it across the view DOT_PX long
        let mut sd = s.d;
        if s.tile < 0.5 && px > 0.0 {
            let across = s.d - view * s.d.dot(view);
            let (al, lmin) = (across.length(), px * DOT_PX * dist);
            if al < lmin {
                sd = if al > 1e-6 { across / al } else { cam_up } * lmin;
            }
        }
        for (ux, uy) in [(0.0f32, 1.0f32), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)] {
            let p = if s.tile < 0.5 {
                let l = sd.length();
                let ax = if l > 1e-4 { sd / l } else { Vec3::Y };
                let side = ax.cross(view).normalize_or(Vec3::X);
                s.head - sd * (1.0 - ux) + side * w * (uy - 0.5)
            } else {
                let up = if view.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
                let rt = up.cross(view).normalize();
                let u2 = view.cross(rt);
                s.head + rt * w * (ux - 0.5) + u2 * w * (uy - 0.5)
            };
            pos.push(p.to_array());
            // (the atlas's rows are symmetric about its middle: the JS's flipped v reads the same)
            uv.push([ux * 0.5 + s.tile * 0.5, 1.0 - uy]);
            uv1.push([widened, w]);
            col.push(c);
        }
        let b = (k * 4) as u32;
        // (both faces: the JS draws them double-sided)
        idx.extend_from_slice(&[b, b + 1, b + 2, b, b + 2, b + 3, b, b + 2, b + 1, b, b + 3, b + 2]);
    }
    fill(mesh, &pos, &uv, &uv1, &col, idx);
}

/// Rebuilds the sprite layers' meshes for this frame's camera.
pub fn draw(
    cam: Single<(&Transform, &Projection), crate::MainCam>,
    sun: Query<&GlobalTransform, With<DirectionalLight>>,
    windows: Query<&Window>,
    mut effects: ResMut<Effects>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (tf, proj) = *cam;
    let (eye, right, up, forward) = (tf.translation, *tf.right(), *tf.up(), *tf.forward());
    let effects = &mut *effects;
    let js = effects.js;
    // metres per pixel per metre of distance
    let fov = if let Projection::Perspective(p) = proj { p.fov } else { 1.0 };
    let height = windows.iter().next().map_or(1080.0, |w| w.resolution.height());
    let px = if js { 0.0 } else { 2.0 * (fov * 0.5).tan() / height.max(1.0) };
    let mut streaks: Vec<Streak> = Vec::new();
    // smoke, dust and spray: the pool, and the wash's ring of billows (the RenderKit's emitter: gamefx.js)
    let mut lit = Vec::new();
    pool_sprites(&effects.fx.mix, &mut lit, None, js);
    let mut glow = Vec::new();
    pool_sprites(&effects.fx.add, &mut glow, (!js).then_some(&mut streaks), js);
    let (mut fires, mut bursts) = (0, 0);
    if let Some(rk) = &effects.fx.rk {
        system_sprites(&effects.wash_dust, &rk.wash.dust, SysLook::Wash, &mut lit, &mut streaks, js);
        system_sprites(&effects.wash_spray, &rk.wash.spray, SysLook::Wash, &mut lit, &mut streaks, js);
        // the burning wrecks' flames and embers, the explosions' spark bursts (gamefx.js's slots)
        for (i, f) in rk.fires.iter().enumerate() {
            fires += f.fire.visible as usize;
            system_sprites(&effects.fires[i], &f.fire, SysLook::Glow, &mut glow, &mut streaks, js);
            system_sprites(&effects.embers[i], &f.embers, SysLook::Glow, &mut glow, &mut streaks, js);
        }
        for (i, b) in rk.bursts.iter().enumerate() {
            bursts += b.s.visible as usize;
            system_sprites(
                &effects.bursts[i],
                &b.s,
                if js { SysLook::Glow } else { SysLook::Spark },
                &mut glow,
                &mut streaks,
                js,
            );
        }
    }
    effects.ring = lit.len() - effects.fx.mix.n;
    if !js && let Some(sun) = sun.iter().next() {
        self_shadow(&mut lit, *sun.back());
    }
    // the streaks of the simulation: tracers, muzzle flashes, ricochets, burning fragments
    if let Some(st) = &effects.fx.streaks {
        let [p, d, c, w] = st.draw();
        for i in 0..st.n {
            streaks.push(Streak {
                head: Vec3::new(p[i * 3], p[i * 3 + 1], p[i * 3 + 2]),
                d: Vec3::new(d[i * 4], d[i * 4 + 1], d[i * 4 + 2]),
                tile: d[i * 4 + 3],
                col: [c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]],
                w: w[i],
            });
        }
    }
    // the rounds the war and the weapons handed in (push_round)
    let n = effects.rounds.len();
    effects.rounds_shown = (n, effects.rounds_shown.1.max(n));
    streaks.append(&mut effects.rounds);
    effects.shown = (streaks.len(), fires, bursts, effects.shown.3);
    // (a layer that was empty and stays empty is not touched: an asset taken mutably is uploaded again)
    let empty = [lit.is_empty(), glow.is_empty(), streaks.is_empty()];
    let was = std::mem::replace(&mut effects.empty, empty);
    for (k, (sprites, sort, handle)) in [(lit, true, &effects.mix), (glow, false, &effects.add)].into_iter().enumerate()
    {
        if !(empty[k] && was[k])
            && let Some(mut mesh) = meshes.get_mut(handle)
        {
            sprite_mesh(sprites, sort, &mut mesh, eye, right, up, forward);
        }
    }
    if !(empty[2] && was[2])
        && let Some(mut mesh) = meshes.get_mut(&effects.streak)
    {
        streak_mesh(&streaks, &mut mesh, eye, up, px);
    }
}

/// Smoke shades itself: the lit puffs' density summed on a 3 m grid, and each puff's sun light cut by the density
/// between it and the sun (four cells toward the sun), so a column is lit on its sun side and dark in its own shadow
/// and a thick cloud has a dark core. Not in the JS (each puff is lit alone, as if the rest were not there). The
/// result goes to puff.wgsl as a negative heat: the share of the sun taken away (at most 85 %).
fn self_shadow(lit: &mut [Sprite], to_sun: Vec3) {
    const CELL: f32 = 3.0;
    let key = |p: Vec3| (p / CELL).floor().as_ivec3();
    let mut grid: bevy::platform::collections::HashMap<IVec3, f32> = Default::default();
    for s in lit.iter().filter(|s| s.heat <= 0.0) {
        let d = s.half.x.max(s.half.y) * 2.0 / CELL;
        *grid.entry(key(s.p)).or_default() += s.col[3] * (d * d).min(4.0);
    }
    for s in lit.iter_mut().filter(|s| s.heat <= 0.0) {
        let sum: f32 = (1..=4).map(|k| grid.get(&key(s.p + to_sun * (CELL * k as f32))).copied().unwrap_or(0.0)).sum();
        let shade = (1.0 - (-0.35 * sum).exp()).min(0.85);
        if shade > 0.01 {
            s.heat = -shade;
        }
    }
}

/// One light being gathered: summed weight, weighted position and colour.
#[derive(Clone, Copy, Default)]
struct Gather {
    w: f32,
    p: Vec3,
    c: Vec3,
}

/// Luminous power (lm) of a light per unit of gathered weight (alpha times size squared in m^2: a 105 mm shell's
/// flash weighs about 140, a burning wreck's fire about 15).
const LUMENS_PER_W: f32 = 2.0e5;
/// Clusters closer than this (m) are one light.
const CLUSTER: f32 = 14.0;

/// The lights of flashes, fireballs and fires, gathered from the pools and the GPU fire slots each frame: the four
/// strongest clusters light the smoke (puff.wgsl's uniform) and the ground and units round them (the engine's point
/// lights, without shadows). Not in the JS, which lights nothing with its effects; the MW2019 look wants an
/// explosion's flash on the ground.
pub fn lights(
    mut effects: ResMut<Effects>,
    time: Res<Time>,
    mut materials: ResMut<Assets<PuffMaterial>>,
    mut q: Query<(&mut PointLight, &mut Transform, &mut Visibility), Without<Camera3d>>,
) {
    let effects = &mut *effects;
    let fx = &effects.fx;
    let js = effects.js;
    let mut cl: Vec<Gather> = Vec::with_capacity(16);
    let mut put = |p: Vec3, w: f32, c: Vec3| {
        if w < 0.3 {
            return;
        }
        if let Some(g) = cl.iter_mut().find(|g| (g.p / g.w - p).length_squared() < CLUSTER * CLUSTER) {
            g.w += w;
            g.p += p * w;
            g.c += c * w;
        } else if cl.len() < 16 {
            cl.push(Gather { w, p: p * w, c: c * w });
        }
    };
    let lin = |c: &[f32]| Vec3::new(c[0].max(0.0).powf(2.2), c[1].max(0.0).powf(2.2), c[2].max(0.0).powf(2.2));
    let d = fx.add.draw();
    for i in 0..d.n {
        let (a, s) = (d.col[i * 4 + 3], d.size[i]);
        put(Vec3::new(d.p[i * 3], d.p[i * 3 + 1], d.p[i * 3 + 2]), a * s * s, lin(&d.col[i * 4..i * 4 + 3]));
    }
    // the fireballs' hot puffs (the lit pool's heat)
    let d = fx.mix.draw();
    let hot = Vec3::new(1.0, 0.45, 0.12);
    for i in 0..d.n {
        let h = d.heat[i];
        if h > 0.15 {
            let s = d.size[i];
            put(Vec3::new(d.p[i * 3], d.p[i * 3 + 1], d.p[i * 3 + 2]), 0.5 * h * d.col[i * 4 + 3] * s * s, hot);
        }
    }
    // the burning wrecks on the GPU, flickering
    let t = time.elapsed_secs();
    if let Some(rk) = &fx.rk {
        for (i, f) in rk.fires.iter().enumerate() {
            if f.fire.visible {
                let flick = 0.8 + 0.2 * (t * 13.0 + i as f32 * 1.7).sin() * (t * 7.3 + i as f32).sin();
                let s = f.fire.scale as f32;
                let p = Vec3::new(f.fire.pos[0] as f32, f.fire.pos[1] as f32 + 1.2 * s, f.fire.pos[2] as f32);
                put(p, (f.fire.opacity / 0.24) as f32 * 6.0 * s * s * flick, Vec3::new(1.0, 0.42, 0.1));
            }
        }
    }
    if js {
        // (the JS lights nothing with its effects)
        cl.clear();
    }
    cl.sort_by(|a, b| b.w.total_cmp(&a.w));
    let mut u = PuffUniform::default();
    let mut lit = 0;
    for (k, e) in effects.point_lights.iter().enumerate() {
        let Ok((mut light, mut tf, mut vis)) = q.get_mut(*e) else { continue };
        let Some(g) = cl.get(k) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        lit += 1;
        let p = g.p / g.w;
        let c = g.c / g.w;
        let c = c / c.max_element().max(1e-4);
        let lm = g.w * LUMENS_PER_W;
        // out to where it gives about 300 lx (a lamp-lit room: a fiftieth of the sun's light is already lost in it)
        let range = (lm / (4.0 * std::f32::consts::PI * 300.0)).sqrt().clamp(8.0, 90.0);
        let radius = (g.w.sqrt() * 0.25).clamp(0.5, 4.0);
        u.lp[k] = p.extend(radius);
        u.lc[k] = (c * lm).extend(0.0);
        *light = PointLight {
            color: Color::linear_rgb(c.x, c.y, c.z),
            intensity: lm,
            range,
            radius,
            shadow_maps_enabled: false,
            ..default()
        };
        tf.translation = p;
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
    }
    effects.shown.3 = lit;
    // the smoke's material is touched only when its lights change (an unchanged material is not uploaded again)
    for h in &effects.mats[..1] {
        let same = materials.get(h).is_some_and(|m| m.u.lp == u.lp && m.u.lc == u.lc);
        if !same && let Some(mut m) = materials.get_mut(h) {
            m.u.lp = u.lp;
            m.u.lc = u.lc;
        }
    }
}
