//! **arms1: the telescope's picture** (brief `docs/ngc1980/native-briefs/arms1.md` goals 4-5; findings
//! `docs/ngc1980/findings/native-arms.md` part 5). Native, no JS source.
//!
//! **How the picture is made.** A second camera ([`ScopeCam`]) stands at the telescope's objective on its axis and
//! renders the world at the telescope's true field of view (6.5 deg at 3x, 2.5 deg at 9x: `ngc_soldier::arms`) into a
//! square HDR image, only while an eye is at the telescope. It renders with the main camera's fixed exposure and no
//! tone mapping of its own, so its pixels are the same linear light the main view holds; the eyepiece glass
//! (`lens_ocular` in the GLB) draws them with [`LensMaterial`] (`scope.wgsl`) into the main view, and the main
//! camera's auto exposure, grade, bloom and tone mapping then treat the picture in the lens and the world around it
//! as one image. The lens shader takes each pixel's view ray from the eye, turns it into the telescope's frame
//! (apparent angle off the axis), and from that: the picture (the image is at infinity, so it does not swim with the
//! eye), the second-plane reticle (fixed in the eye: ART II), the field stop with a darker edge, a slight blur and
//! colour fringe towards the rim, and the eye box: the overlap of the eye's pupil with the exit pupil where that
//! direction's rays cross the exit pupil's plane (`ngc_soldier::arms::Telescope::eye_box`, the same model), so that
//! off the axis the picture dims from one side and goes black, and too near or too far the black closes in from the
//! edge. Outside the lens the main view goes on at its own field of view; the telescope's body near the eye is out of
//! focus (the engine's depth of field, focused at the target, the eye's 3 mm pupil).
//!
//! **What it costs and how it is kept down:** the image's side follows the lens's size on screen (1.25 x, 256-1024
//! px); no temporal anti-aliasing, no ambient occlusion, no contact shadows, no motion blur or bloom of its own (the
//! main view's apply); near 1 m, far 8 km; the narrow frustum culls most of the world; the sun's shadow cascades are
//! the engine's per view (not shared: the findings measure what that costs). Measured by `--scope-test` with the
//! telescope up and down in three places (the findings' table).
//!
//! **`--scope-test [open|village|war]`** (with `--free`; `--war 4` for the war): the M21 on a rest on HOME ISLAND
//! (the war: at the village, clear of the craft the war parks on the pad) with targets at 100, 300 and 600 m on the clearest bearing from the rest; the camera at the eye point steps
//! through a script (eye on the axis, off it, too close, too far, 9x, the cam set for 600 m, a shot, the telescope
//! down), saves a picture at the end of each step into the `--shot` file's folder (`scope-<place>-<step>.png`) and the
//! frame times of each step into `scope-<place>.txt`, then exits.
//!
//! main.rs carries `mod scope;`, the plugin, the option's name in its parser (each line marked `arms1`), and the type
//! [`crate::MainCam`] that every query of "the" camera now uses, so that a second camera does not make them fail.

use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::asset::uuid_handle;
use bevy::camera::{Exposure, Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::shader::{Shader, ShaderRef};
use ngc_soldier::arms::{ART2, Telescope};
use std::path::{Path, PathBuf};
use std::time::Instant;

const SCOPE_SHADER: Handle<Shader> = uuid_handle!("30193bba-56e3-435a-a0f4-ccb8a1bdb82e");
static GLB: &[u8] = include_bytes!("../../../assets/arms/m21.glb");
static ARMS_JSON: &str = include_str!("../../../assets/arms/arms.json");
/// The sky behind the picture and the haze in it (linear, at the main camera's exposure ev100 13: a clear sky's
/// ~5000 cd/m2 near the horizon), in place of the engine's sky this camera cannot have.
const SKY: Color = Color::linear_rgb(0.30, 0.42, 0.62);
const HAZE: Color = Color::linear_rgb(0.40, 0.50, 0.64);
/// The share of the raw sunlight that reaches the ground through the engine's sky (the main view's light); the
/// telescope's camera has no sky and gets it all, so its picture is scaled by this in the lens (est. 0.75: a clear
/// sky's transmittance at a 40 deg sun).
const SUN_THROUGH_SKY: f32 = 0.75;

/// The telescope's camera (the main camera's queries leave it out: [`crate::MainCam`]).
#[derive(Component)]
pub struct ScopeCam;

/// The uniforms of `scope.wgsl` (all in world space; angles as tangents in the eye).
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct LensParams {
    /// xyz the eyepiece's centre, w the eye relief (m)
    pub o: Vec4,
    /// xyz the telescope's forward, w the power
    pub f: Vec4,
    /// xyz its right, w tan of the apparent field's half angle
    pub r: Vec4,
    /// xyz its up, w the exit pupil's radius (m)
    pub u: Vec4,
    /// x the eye pupil's radius (m), y the reticle (2 ART II, 1 ART I, 0 none), z the 1 m stadia's apparent height,
    /// w the dots' apparent offset (tan)
    pub ret: Vec4,
    /// x the rim's blur (texels), y the rim's colour fringe, z the edge's darkening, w the transmission
    pub look: Vec4,
    /// x 1 while the picture is live (0: the camera is off: the glass shows the tube's dark), y the image's side (px)
    pub live: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct LensMaterial {
    #[uniform(0)]
    pub p: LensParams,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

impl Material for LensMaterial {
    fn fragment_shader() -> ShaderRef {
        SCOPE_SHADER.into()
    }
    /// Not in the depth prepass: the depth of field (and the ambient occlusion) then read the depth of what lies
    /// behind the glass, so the picture, whose image is at infinity, stays sharp while the telescope's body at a few
    /// centimetres blurs. The main pass still tests and writes its depth.
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    /// Drawn in the transparent pass (opaque, alpha 1), after every opaque surface: it writes no depth, so the depth
    /// of field reads what lies behind the glass and keeps the picture sharp (a glass in the opaque pass wrote its
    /// 8 cm depth and the whole picture blurred: the second open run).
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// The asset's data (arms.json): what the program reads of it.
#[derive(Clone, Debug)]
pub struct Arms {
    /// the eyepiece's centre and the eye at the telescope (weapon frame, m)
    pub eyepiece: Vec3,
    pub objective: Vec3,
    /// the telescope's pivot (the front ring) and its axis of turn for the cam
    pub scope_pivot: Vec3,
    pub scope_axis: Vec3,
    pub ring_axis: Vec3,
    pub ring_range_deg: f32,
    /// the lens caps' hinge axes (open: turned 105 deg)
    pub cap_rear_axis: Vec3,
    pub cap_front_axis: Vec3,
}

impl Arms {
    pub fn load() -> Self {
        let j: serde_json::Value = serde_json::from_str(ARMS_JSON).expect("arms.json");
        let v = |a: &serde_json::Value| {
            Vec3::new(
                a[0].as_f64().unwrap_or(0.0) as f32,
                a[1].as_f64().unwrap_or(0.0) as f32,
                a[2].as_f64().unwrap_or(0.0) as f32,
            )
        };
        Self {
            eyepiece: v(&j["sockets"]["scope_axis_rear"]["point"]),
            objective: v(&j["sockets"]["scope_axis_front"]["point"]),
            scope_pivot: v(&j["parts"]["scope"]["pivot"]),
            scope_axis: v(&j["parts"]["scope"]["axis"]),
            ring_axis: v(&j["parts"]["power_ring"]["axis"]),
            ring_range_deg: j["parts"]["power_ring"]["range"][1].as_f64().unwrap_or(150.0) as f32,
            cap_rear_axis: v(&j["parts"]["cap_rear"]["axis"]),
            cap_front_axis: v(&j["parts"]["cap_front"]["axis"]),
        }
    }
}

/// The state of the telescope in use: what the lens and the camera are set from each frame.
#[derive(Resource)]
pub struct Scope {
    pub t: Telescope,
    pub arms: Arms,
    pub power: f64,
    /// the range the cam is set for (m; the auto-ranging mode turns it with the power)
    pub cam_range: f64,
    /// the zero's own tilt of the telescope against the bore (rad): the 300 m zero dialled in
    pub zero_tilt: f64,
    pub image: Handle<Image>,
    pub side: u32,
    /// a second image of half the side, and whether it is in use (the cost steps of the test); the far plane (m)
    pub small: Handle<Image>,
    pub use_small: bool,
    pub far: f32,
    pub material: Handle<LensMaterial>,
    pub camera: Option<Entity>,
    /// the rifle's root (the GLB's scene) and its named nodes, once spawned
    pub rifle: Option<Entity>,
    pub nodes: Vec<(String, Entity)>,
    pub lens_swapped: bool,
    /// the picture is live this frame
    pub live: bool,
    pub live_frames: u64,
}

pub struct ScopePlugin;

impl Plugin for ScopePlugin {
    fn build(&self, app: &mut App) {
        let shader = Shader::from_wgsl(include_str!("scope.wgsl"), "ngc1980/scope.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&SCOPE_SHADER, shader);
        app.world_mut().resource_mut::<EmbeddedAssetRegistry>().insert_asset(
            PathBuf::from("native/assets/arms/m21.glb"),
            Path::new("ngc_arms/m21.glb"),
            GLB,
        );
        app.add_plugins(MaterialPlugin::<LensMaterial>::default());
        let Some(test) = ScopeTest::from_args() else { return };
        app.insert_resource(test)
            .add_systems(PostStartup, test_init)
            // after every Update system has placed the camera (the war's own included), before the transforms are
            // propagated: the rifle, the eye, the telescope's parts and its camera all of this frame
            .add_systems(
                PostUpdate,
                (find_nodes, test_step, set_lens, test_timing)
                    .chain()
                    .before(bevy::transform::TransformSystems::Propagate),
            );
    }
}

/// For main.rs's parser: `true` when `k` is this module's option (its optional value is taken with it).
pub fn takes(k: &str) -> bool {
    k == "--scope-test"
}

/// The GLB's scene, to spawn with `WorldAssetRoot`.
pub fn rifle_scene(assets: &AssetServer) -> Handle<WorldAsset> {
    assets.load("embedded://ngc_arms/m21.glb#Scene0")
}

/// Make the telescope's state: its image (side from the window's height and the lens's apparent size at the main
/// camera's field of view) and its lens material.
pub fn make_scope(
    images: &mut Assets<Image>,
    lenses: &mut Assets<LensMaterial>,
    window_h: f32,
    main_fov: f32,
) -> Scope {
    let t = ART2;
    let lens_px = window_h * (2.0 * t.apparent_half(t.power[1]) as f32) / main_fov;
    let side = ((lens_px * 1.25 / 64.0).ceil() as u32 * 64).clamp(256, 1024);
    let image = images.add(Image::new_target_texture(side, side, TextureFormat::Rgba16Float, None));
    let material = lenses.add(LensMaterial { p: LensParams::default(), picture: image.clone() });
    Scope {
        t,
        arms: Arms::load(),
        power: 3.0,
        cam_range: 300.0,
        zero_tilt: t.bore_angle(t.zero),
        small: images.add(Image::new_target_texture(side / 2, side / 2, TextureFormat::Rgba16Float, None)),
        use_small: false,
        far: 8000.0,
        image,
        side,
        material,
        camera: None,
        rifle: None,
        nodes: Vec::new(),
        lens_swapped: false,
        live: false,
        live_frames: 0,
    }
}

/// The telescope's camera (inactive until an eye is at the telescope).
pub fn spawn_scope_camera(commands: &mut Commands, scope: &Scope) -> Entity {
    commands
        .spawn((
            ScopeCam,
            Camera3d::default(),
            // the engine's sky (bevy_pbr 0.19 `atmosphere`) serves one camera only (`write_atmosphere_buffer` takes the
            // single camera with `AtmosphereSettings`; two make every view's bind group lose it: a validation error,
            // seen 2026-11-23): this camera has no atmosphere. In its place a sky colour, an ambient light from the
            // sky and a distance haze, at the main camera's exposure (a native departure: findings part 5)
            Camera { order: -1, is_active: false, clear_color: ClearColorConfig::Custom(SKY), ..default() },
            RenderTarget::from(scope.image.clone()),
            Projection::Perspective(PerspectiveProjection {
                fov: scope.t.fov_at(scope.power) as f32,
                near: 1.0,
                far: 8000.0,
                aspect_ratio: 1.0,
                ..default()
            }),
            Transform::default(),
            Exposure { ev100: 13.0 },
            Tonemapping::None,
            Hdr,
            Msaa::Off,
            AmbientLight { color: Color::linear_rgb(0.78, 0.86, 1.0), brightness: 1500.0, ..default() },
            DistanceFog {
                color: HAZE,
                directional_light_color: Color::NONE,
                directional_light_exponent: 8.0,
                falloff: FogFalloff::from_visibility(40_000.0),
            },
        ))
        .id()
}

impl Scope {
    fn node(&self, name: &str) -> Option<Entity> {
        self.nodes.iter().find(|(n, _)| n == name).map(|(_, e)| *e)
    }
    /// The telescope's tilt against the bore (rad): the zero plus the cam (the line turned down: the bore points
    /// higher than the line for longer ranges).
    pub fn tilt(&self) -> f64 {
        self.zero_tilt + self.t.cam_angle(self.cam_range)
    }
}

/// The telescope's frame in the world: (eyepiece centre, forward, right, up), from the rifle's transform and the tilt.
pub fn scope_frame(rifle: &GlobalTransform, s: &Scope) -> (Vec3, Vec3, Vec3, Vec3) {
    let a = &s.arms;
    let turn = Quat::from_axis_angle(a.scope_axis.normalize(), s.tilt() as f32);
    let local = |p: Vec3| a.scope_pivot + turn * (p - a.scope_pivot);
    let eye = rifle.transform_point(local(a.eyepiece));
    let obj = rifle.transform_point(local(a.objective));
    let f = (obj - eye).normalize();
    let up0 = rifle.rotation() * (turn * Vec3::Y);
    let r = f.cross(up0).normalize();
    let u = r.cross(f);
    (eye, f, r, u)
}

/// The rifle's nodes by name, once the scene has spawned: hide the far levels, swap the eyepiece's material.
fn find_nodes(
    mut commands: Commands,
    mut scope: ResMut<Scope>,
    names: Query<(Entity, &Name)>,
    children: Query<&Children>,
    std_mats: Query<(), With<MeshMaterial3d<StandardMaterial>>>,
) {
    let Some(root) = scope.rifle else { return };
    if scope.lens_swapped {
        return;
    }
    let mut found = Vec::new();
    for d in children.iter_descendants(root) {
        if let Ok((e, n)) = names.get(d) {
            found.push((n.as_str().to_string(), e));
        }
    }
    if !found.iter().any(|(n, _)| n == "lod0_lens_ocular") {
        return;
    }
    scope.nodes = found;
    for n in ["m21_lod1", "m21_lod2"] {
        if let Some(e) = scope.node(n) {
            commands.entity(e).insert(Visibility::Hidden);
        }
    }
    let lens = scope.node("lod0_lens_ocular").expect("found");
    let mut swapped = 0;
    for d in std::iter::once(lens).chain(children.iter_descendants(lens)) {
        if std_mats.get(d).is_ok() {
            commands
                .entity(d)
                .remove::<MeshMaterial3d<StandardMaterial>>()
                .insert(MeshMaterial3d(scope.material.clone()));
            swapped += 1;
        }
    }
    scope.lens_swapped = swapped > 0;
    info!("scope: rifle's nodes found ({}), eyepiece glass swapped ({swapped})", scope.nodes.len());
}

/// Each frame: the telescope's parts turned (cam, power ring), its camera placed and switched by the eye's place, the
/// lens's uniforms.
fn set_lens(
    mut scope: ResMut<Scope>,
    mut lenses: ResMut<Assets<LensMaterial>>,
    main: Single<Entity, crate::MainCam>,
    mut tfs: Query<&mut Transform, Without<ScopeCam>>,
    mut cams: Query<(&mut Camera, &mut Transform, &mut Projection, &mut RenderTarget), With<ScopeCam>>,
) {
    // (the rifle's root and the main camera have no parent: their transforms are their places in the world, read
    // before the propagation so that everything drawn this frame agrees)
    let Some(rifle) = scope.rifle.and_then(|r| tfs.get(r).ok()) else { return };
    let rifle = GlobalTransform::from(*rifle);
    let Ok(main) = tfs.get(*main).map(|t| GlobalTransform::from(*t)) else { return };
    let a = scope.arms.clone();
    // the parts: the telescope turned by the zero and the cam about its front ring; the power ring by the power
    if let Some(e) = scope.node("lod0_scope")
        && let Ok(mut tf) = tfs.get_mut(e)
    {
        tf.rotation = Quat::from_axis_angle(a.scope_axis.normalize(), scope.tilt() as f32);
    }
    if let Some(e) = scope.node("lod0_power_ring")
        && let Ok(mut tf) = tfs.get_mut(e)
    {
        let k = (scope.power - scope.t.power[0]) / (scope.t.power[1] - scope.t.power[0]);
        tf.rotation = Quat::from_axis_angle(a.ring_axis.normalize(), (k as f32 * a.ring_range_deg).to_radians());
    }
    // the lens caps open while the telescope is in use
    for (n, ax) in [("lod0_cap_rear", a.cap_rear_axis), ("lod0_cap_front", a.cap_front_axis)] {
        if let Some(e) = scope.node(n)
            && let Ok(mut tf) = tfs.get_mut(e)
        {
            tf.rotation = Quat::from_axis_angle(ax.normalize(), 105f32.to_radians());
        }
    }
    let (o, f, r, u) = scope_frame(&rifle, &scope);
    // the eye at the telescope: within 0.25 m of the eyepiece, behind it, looking along it
    let eye = main.translation();
    let rel = eye - o;
    let behind = -rel.dot(f);
    let at = behind > 0.0 && behind < 0.25 && (rel + f * behind).length() < 0.03 && main.forward().dot(f) > 0.9;
    scope.live = at;
    if at {
        scope.live_frames += 1;
    }
    let p = scope.power;
    if let Some(cam_e) = scope.camera
        && let Ok((mut cam, mut tf, mut proj, mut target)) = cams.get_mut(cam_e)
    {
        cam.is_active = at;
        let want = if scope.use_small { scope.small.clone() } else { scope.image.clone() };
        if !matches!(&*target, RenderTarget::Image(i) if i.handle == want) {
            *target = RenderTarget::from(want);
        }
        let obj = o + f * 0.33;
        *tf = Transform::from_translation(obj).looking_to(f, u);
        if let Projection::Perspective(pp) = &mut *proj {
            pp.fov = scope.t.fov_at(p) as f32;
            pp.far = scope.far;
        }
    }
    let t = scope.t;
    let (stadia, dots) = t.reticle_apparent();
    let side = if scope.use_small { scope.side / 2 } else { scope.side } as f32;
    let picture = if scope.use_small { scope.small.clone() } else { scope.image.clone() };
    let m = scope.material.clone();
    if let Some(mut mat) = lenses.get_mut(&m) {
        if mat.picture != picture {
            mat.picture = picture;
        }
        mat.p = LensParams {
            o: o.extend(t.eye_relief as f32),
            f: f.extend(p as f32),
            r: r.extend(t.apparent_half(p).tan() as f32),
            u: u.extend((t.exit_pupil(p) * 0.5) as f32),
            ret: Vec4::new((t.eye_pupil * 0.5) as f32, 2.0, stadia.tan() as f32, dots.tan() as f32),
            // (transmission: the glass's 0.88 x the sunlight the engine's sky takes out of the main view's light and the
            // telescope's camera, without that sky, does not: ~0.75 at the sun's 40 deg; the first pictures were pale)
            look: Vec4::new(1.6, 0.0035, 0.45, 0.88 * SUN_THROUGH_SKY),
            live: Vec4::new(if at { 1.0 } else { 0.0 }, side, 0.0, 0.0),
        };
    }
}

// ---------------------------------------------------------------- the test scene ----------------------------------

/// Where the test stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// HOME ISLAND's pad: open ground
    Open,
    /// the village by the pad (poppath's `village` camera)
    Village,
    /// the pad with the war running (`--war 4`)
    War,
}

/// One step of the script: frames, the eye's offset from the eye point (right, up, back: m), the power, the cam's
/// range, a shot at the step's start, the telescope down (its camera off).
#[derive(Clone, Copy, Debug)]
struct Step {
    name: &'static str,
    frames: u32,
    eye: [f32; 3],
    power: f64,
    cam: f64,
    shot: bool,
    down: bool,
    /// the picture is taken this many frames into the step (else at its end)
    pic_at: Option<u32>,
    /// the cost steps: 1 the image at half its side, 2 the far plane at 2 km
    variant: u8,
}

const fn step(name: &'static str, eye: [f32; 3], power: f64, cam: f64) -> Step {
    Step { name, frames: 180, eye, power, cam, shot: false, down: false, pic_at: None, variant: 0 }
}

const SCRIPT: &[Step] = &[
    step("settle", [0.0; 3], 3.0, 300.0),
    step("axis-3x", [0.0; 3], 3.0, 300.0),
    // (9x with the cam left at 300 m: the ART II's power ring unlocked from the cam, FM 23-10 B-8c(4), so that the
    // picture stays on the 300 m target)
    step("off-axis-3mm-9x", [0.003, 0.0, 0.0], 9.0, 300.0),
    step("off-axis-8mm-3x", [0.008, 0.0, 0.0], 3.0, 300.0),
    step("too-close-30mm", [0.0, 0.0, -0.030], 9.0, 300.0),
    step("too-far-40mm", [0.0, 0.0, 0.040], 9.0, 300.0),
    step("power-9x", [0.0; 3], 9.0, 300.0),
    step("cam-300m-6x", [0.0; 3], 6.0, 300.0),
    step("cam-600m-6x", [0.0; 3], 6.0, 600.0),
    Step {
        name: "shot-40ms",
        frames: 180,
        eye: [0.0; 3],
        power: 6.0,
        cam: 300.0,
        shot: true,
        down: false,
        pic_at: Some(0),
        variant: 0,
    },
    step("after-shot", [0.0; 3], 6.0, 300.0),
    Step {
        name: "down",
        frames: 240,
        eye: [0.0; 3],
        power: 3.0,
        cam: 300.0,
        shot: false,
        down: true,
        pic_at: None,
        variant: 0,
    },
    step("up-again", [0.0; 3], 3.0, 300.0),
    Step { variant: 1, ..step("cost-half-image", [0.0; 3], 3.0, 300.0) },
    Step { variant: 2, ..step("cost-far-2km", [0.0; 3], 3.0, 300.0) },
    // the sun's shadows off (both views): what the second view's shadow cascades cost is the difference of the
    // differences
    Step { variant: 3, ..step("cost-noshadow-up", [0.0; 3], 3.0, 300.0) },
    Step { variant: 3, down: true, frames: 240, ..step("cost-noshadow-down", [0.0; 3], 3.0, 300.0) },
];

#[derive(Resource)]
pub struct ScopeTest {
    place: Place,
    out_dir: PathBuf,
    /// the rest and the bearing (rad, the rifle's -Z toward it) chosen at start
    rest: Vec3,
    bearing: f32,
    /// the aim (pitch, rad) that lays the zeroed line on the 300 m target
    pitch: f32,
    i: usize,
    frame: u32,
    last: Option<Instant>,
    times: Vec<(String, bool, Vec<f32>)>,
    shot_t: Option<f32>,
    targets: Vec<(f32, Vec3)>,
    done: bool,
}

impl ScopeTest {
    fn from_args() -> Option<Self> {
        let args: Vec<String> = std::env::args().collect();
        let i = args.iter().position(|a| a == "--scope-test")?;
        let place = match args.get(i + 1).map(String::as_str) {
            Some("village") => Place::Village,
            Some("war") => Place::War,
            _ => Place::Open,
        };
        let shot = args.iter().position(|a| a == "--shot").and_then(|i| args.get(i + 1)).cloned().unwrap_or_default();
        let out_dir = Path::new(&shot).parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        Some(Self {
            place,
            out_dir,
            rest: Vec3::ZERO,
            bearing: 0.0,
            pitch: 0.0,
            i: 0,
            frame: 0,
            last: None,
            times: Vec::new(),
            shot_t: None,
            targets: Vec::new(),
            done: false,
        })
    }
    fn tag(&self) -> &'static str {
        match self.place {
            Place::Open => "open",
            Place::Village => "village",
            Place::War => "war",
        }
    }
}

/// The rifle on its rest, the targets, the telescope's camera.
#[allow(clippy::too_many_arguments)]
fn test_init(
    mut commands: Commands,
    mut test: ResMut<ScopeTest>,
    ground: Res<crate::huey::Ground>,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut lenses: ResMut<Assets<LensMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    windows: Query<&Window>,
    mut main: Single<(Entity, &mut Projection), crate::MainCam>,
) {
    let mut zone = ground.0.lock().expect("ground");
    let (bx, bz, prefer) = match test.place {
        // (the war parks its craft on the pad: the war's test stands at the village, clear of them)
        Place::Village | Place::War => (-1405.0, 1512.0, Some((-1375.0f64 - -1405.0, 1492.0f64 - 1512.0))),
        _ => {
            let pad = zone.pads[0];
            (pad.x + 12.0, pad.z + 12.0, None)
        }
    };
    let gy = zone.exact(bx, bz).max(0.0);
    // (the eye 4 m up, the rifle on a stand as on a roof or a tower: from 1 and 1.5 m the grass and bushes the program
    // grows round the eye stood in the line and hid the 300 m target; the log's target bearings said the line was on it)
    let eye_h = gy + 4.0;
    // the bearing with the clearest line to 600 m (the ground below the line from the rest to each target), within
    // 60 deg of the preferred direction where there is one
    let mut best = (f64::NEG_INFINITY, 0.0f64);
    for k in 0..72 {
        let a = k as f64 * std::f64::consts::TAU / 72.0;
        if let Some((px, pz)) = prefer {
            let pa = px.atan2(-pz);
            let d = (a - pa + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
            if d.abs() > 1.05 {
                continue;
            }
        }
        let (dx, dz) = (a.sin(), -a.cos());
        // the ground's clearance under a level line from the eye to 600 m, every 5 m from 20 m (the boards are then set
        // on masts up to that line where the ground dips: a rise at 100 m had hidden the 300 m board)
        let mut clear = f64::INFINITY;
        for j in 4..118 {
            let s = j as f64 * 5.0;
            clear = clear.min(eye_h - zone.exact(bx + dx * s, bz + dz * s).max(0.0));
        }
        // land under the targets (not the sea): prefer it
        let land = (zone.exact(bx + dx * 300.0, bz + dz * 300.0) > 0.5) as i32 as f64 * 2.0;
        if clear + land > best.0 {
            best = (clear + land, a);
        }
    }
    let a = best.1;
    let (dx, dz) = (a.sin(), -a.cos());
    test.rest = Vec3::new(bx as f32, eye_h as f32 - 0.064, bz as f32);
    test.bearing = a as f32;
    // targets: an E-type silhouette (0.5 x 1.0 m, olive) on a white 1.2 x 1.7 m board with a 1 m black bar beside it
    let board = mats.add(StandardMaterial {
        base_color: Color::srgb(0.82, 0.80, 0.74),
        perceptual_roughness: 0.9,
        ..default()
    });
    let olive = mats.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.27, 0.16),
        perceptual_roughness: 0.9,
        ..default()
    });
    let black = mats.add(StandardMaterial {
        base_color: Color::srgb(0.03, 0.03, 0.03),
        perceptual_roughness: 0.9,
        ..default()
    });
    let post = mats.add(StandardMaterial {
        base_color: Color::srgb(0.30, 0.22, 0.14),
        perceptual_roughness: 0.9,
        ..default()
    });
    // (each target off the line by its own amount, so that the nearer do not hide the farther: 100 m 5 m left, 600 m
    // 3 m right)
    for (d, side) in [(100.0f64, -5.0f64), (300.0, 0.0), (600.0, 3.0)] {
        let x = bx + dx * d - dz * side;
        let z = bz + dz * d + dx * side;
        // (on a mast up to the eye's level less 0.3 m where the ground lies lower, at least 2 m up: at ground level the
        // 300 and 600 m boards were hidden by the ground between)
        let g = zone.exact(x, z).max(0.0) as f32;
        let y = (g + 2.0).max(eye_h as f32 - 0.3 - 1.35);
        let mast = y - g + 0.5;
        let face = Transform::from_xyz(x as f32, y, z as f32).with_rotation(Quat::from_rotation_y(-(a as f32)));
        let root = commands.spawn((face, Visibility::default(), Name::new(format!("scope-target-{d}")))).id();
        let mut add = |m: Handle<StandardMaterial>, size: Vec3, at: Vec3| {
            let c = commands
                .spawn((
                    Mesh3d(meshes.add(Cuboid::from_size(size))),
                    MeshMaterial3d(m),
                    Transform::from_translation(at),
                ))
                .id();
            commands.entity(root).add_child(c);
        };
        add(board.clone(), Vec3::new(1.2, 1.7, 0.03), Vec3::new(0.0, 1.35, 0.0));
        add(olive.clone(), Vec3::new(0.5, 0.75, 0.02), Vec3::new(0.0, 1.0, 0.03));
        add(olive.clone(), Vec3::new(0.24, 0.25, 0.02), Vec3::new(0.0, 1.5, 0.03));
        add(black.clone(), Vec3::new(0.1, 1.0, 0.02), Vec3::new(0.5, 1.35, 0.03));
        for px in [-0.5f32, 0.5] {
            add(post.clone(), Vec3::new(0.08, mast, 0.08), Vec3::new(px, 0.5 - mast * 0.5, -0.05));
        }
        test.targets.push((d as f32, Vec3::new(x as f32, y + 1.25, z as f32)));
    }
    // the rest: a sandbag-coloured block under the fore-end
    let sand = mats.add(StandardMaterial {
        base_color: Color::srgb(0.45, 0.40, 0.30),
        perceptual_roughness: 1.0,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_size(Vec3::new(0.32, (eye_h - gy) as f32 - 0.10, 0.28)))),
        MeshMaterial3d(sand),
        Transform::from_translation(
            test.rest + Vec3::new((dx * 0.55) as f32, -((eye_h - gy) as f32 - 0.10) * 0.5 - 0.06, (dz * 0.55) as f32),
        ),
    ));
    let h = windows.iter().next().map_or(1080.0, |w| w.physical_height() as f32);
    let main_e = main.0;
    // the eye 84 mm behind the eyepiece: the main camera's near plane (0.3 m) would cut the telescope away
    let fov = match &mut *main.1 {
        Projection::Perspective(p) => {
            p.near = 0.01;
            p.fov
        }
        _ => 1.0,
    };
    let mut scope = make_scope(&mut images, &mut lenses, h, fov);
    scope.camera = Some(spawn_scope_camera(&mut commands, &scope));
    scope.rifle =
        Some(commands.spawn((WorldAssetRoot(rifle_scene(&assets)), Transform::default(), Name::new("m21"))).id());
    // the eye focused at the target: the telescope's body near the eye out of focus (3 mm pupil)
    let mut dof = bevy::post_process::dof::DepthOfField { focal_distance: 300.0, max_depth: 1.0e4, ..default() };
    let fl = bevy::post_process::dof::calculate_focal_length(dof.sensor_height, fov);
    dof.aperture_f_stops = fl / 0.003;
    commands.entity(main_e).insert(dof);
    info!(
        "scope-test {}: rest at ({:.1}, {:.1}, {:.1}), bearing {:.0} deg, line clearance {:.1} m, image {} px",
        test.tag(),
        test.rest.x,
        test.rest.y,
        test.rest.z,
        a.to_degrees(),
        best.0,
        scope.side
    );
    commands.insert_resource(scope);
}

/// The script: the rifle laid on the 300 m target, the eye placed, the power and cam set, the shot's recoil.
fn test_step(
    mut test: ResMut<ScopeTest>,
    mut scope: Option<ResMut<Scope>>,
    mut tfs: Query<&mut Transform, crate::MainCam>,
    mut rifles: Query<&mut Transform, Without<Camera3d>>,
    time: Res<Time>,
    mut suns: Query<&mut DirectionalLight>,
) {
    let Some(scope) = scope.as_mut() else { return };
    let Some(root) = scope.rifle else { return };
    if test.done || test.i >= SCRIPT.len() {
        return;
    }
    let st = SCRIPT[test.i];
    scope.power = st.power;
    scope.cam_range = st.cam;
    scope.use_small = st.variant == 1;
    scope.far = if st.variant == 2 { 2000.0 } else { 8000.0 };
    for mut sun in &mut suns {
        let on = st.variant != 3;
        if sun.shadow_maps_enabled != on {
            sun.shadow_maps_enabled = on;
        }
    }
    // lay the rifle: the telescope's line (the zero and the cam's range) on the target at the cam's range (300 or
    // 600 m), its yaw and pitch from the rest
    let aim_at =
        test.targets.iter().find(|t| t.0 as f64 == st.cam).or_else(|| test.targets.iter().find(|t| t.0 == 300.0));
    let tgt = aim_at.map(|t| t.1).unwrap_or(test.rest);
    let to = tgt - test.rest;
    let dist = Vec2::new(to.x, to.z).length();
    let line_pitch = (to.y / dist).atan();
    test.bearing = to.x.atan2(-to.z);
    test.pitch = line_pitch + scope.tilt() as f32;
    // the shot: a kick that turns the muzzle up and pushes the rifle back, then settles (the crate's spring)
    if st.shot && test.frame == 0 {
        test.shot_t = Some(0.0);
    }
    let (kick, back) = match test.shot_t.as_mut() {
        Some(t) => {
            *t += time.delta_secs();
            let w = ngc_soldier::data::KICK_W as f32;
            let j = ngc_soldier::arms::recoil_impulse() as f32;
            let omega0 = j * ngc_soldier::arms::m21::RISE as f32;
            let resp = *t * (-w * *t).exp();
            (omega0 * resp, 0.015 * w * resp * std::f32::consts::E)
        }
        None => (0.0, 0.0),
    };
    let rot = Quat::from_rotation_y(-test.bearing) * Quat::from_rotation_x(test.pitch + kick);
    // the rest is under the eye point: the rifle's origin (the butt plate) behind it
    let a = scope.arms.clone();
    let eye_local = a.eyepiece + Vec3::new(0.0, 0.0, scope.t.eye_relief as f32);
    let origin = test.rest - rot * (eye_local - Vec3::new(0.0, a.eyepiece.y, 0.0)) + rot * Vec3::new(0.0, 0.0, back);
    if let Ok(mut tf) = rifles.get_mut(root) {
        *tf = Transform::from_translation(origin).with_rotation(rot);
    }
    // the eye: at the eye point of the telescope as laid without the kick (the head does not follow the kick at
    // once), offset by the step's (right, up, back); looking along the line
    let rest_rot = Quat::from_rotation_y(-test.bearing) * Quat::from_rotation_x(test.pitch);
    let rest_tf = GlobalTransform::from(
        Transform::from_translation(test.rest - rest_rot * (eye_local - Vec3::new(0.0, a.eyepiece.y, 0.0)))
            .with_rotation(rest_rot),
    );
    let (o, f, r, u) = scope_frame(&rest_tf, scope);
    if test.frame == 1 {
        // where each target is in the telescope's field (true mrad right, up of the line), for the findings
        let tg: Vec<String> = test
            .targets
            .iter()
            .map(|(d, p)| {
                let v = *p - o;
                let z = v.dot(f);
                format!("{d:.0} m: {:+.1} / {:+.1}", v.dot(r) / z * 1e3, v.dot(u) / z * 1e3)
            })
            .collect();
        info!(
            "scope-test step {}: line {:.4},{:.4},{:.4} pitch {:.3} deg; targets (mrad right / up): {}",
            st.name,
            f.x,
            f.y,
            f.z,
            f.y.asin().to_degrees(),
            tg.join(", ")
        );
    }
    let eye = o - f * (scope.t.eye_relief as f32 + st.eye[2]) + r * st.eye[0] + u * st.eye[1];
    let eye = if st.down { eye - f * 0.4 + u * 0.12 } else { eye };
    for mut tf in &mut tfs {
        *tf = Transform::from_translation(eye).looking_to(f, u);
    }
}

/// Frame times per step, the pictures, the report, the exit.
fn test_timing(
    mut commands: Commands,
    mut test: ResMut<ScopeTest>,
    scope: Option<Res<Scope>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(scope) = scope else { return };
    if test.done {
        // a few frames for the last picture to be written, then leave
        test.frame += 1;
        if test.frame > 12 {
            exit.write(AppExit::Success);
        }
        return;
    }
    if !scope.lens_swapped {
        return;
    }
    let now = Instant::now();
    let dt = test.last.map(|l| (now - l).as_secs_f32() * 1e3);
    test.last = Some(now);
    let st = SCRIPT[test.i];
    if test.times.len() <= test.i {
        test.times.push((st.name.to_string(), scope.live, Vec::new()));
    }
    if let Some(ms) = dt
        && test.frame >= 30
        && !st.shot
    {
        let i = test.i;
        test.times[i].1 = scope.live;
        test.times[i].2.push(ms);
    }
    let pic = st.pic_at.map_or(test.frame + 1 == st.frames, |k| test.frame == k + 2);
    if pic && st.name != "settle" {
        let path = test.out_dir.join(format!("scope-{}-{}.png", test.tag(), st.name));
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    test.frame += 1;
    if test.frame >= st.frames {
        test.frame = 0;
        test.i += 1;
        if !st.shot {
            test.shot_t = None;
        }
        if test.i >= SCRIPT.len() {
            test.done = true;
            let mut rep = format!(
                "scope-test {} (ngc1980 {}): telescope image {} px square, picture live {} frames\nstep                  live  frames  avg ms  median  p95\n",
                test.tag(),
                option_env!("NGC_COMMIT").unwrap_or("native"),
                scope.side,
                scope.live_frames
            );
            for (n, live, v) in &test.times {
                if v.is_empty() {
                    continue;
                }
                let mut s = v.clone();
                s.sort_by(|a, b| a.total_cmp(b));
                let avg = s.iter().sum::<f32>() / s.len() as f32;
                rep.push_str(&format!(
                    "{n:<21} {:<5} {:>6}  {avg:>6.3}  {:>6.3}  {:>6.3}\n",
                    if *live { "up" } else { "down" },
                    s.len(),
                    s[s.len() / 2],
                    s[(s.len() as f32 * 0.95) as usize]
                ));
            }
            print!("{rep}");
            let _ = std::fs::write(test.out_dir.join(format!("scope-{}.txt", test.tag())), &rep);
        }
    }
}
