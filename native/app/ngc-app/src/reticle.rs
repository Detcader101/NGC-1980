//! The UH-1H's reflex sight drawn and harmonised on real rounds (`NGC_ROUNDS=real` only; with the default nothing
//! of this runs and the combining glass is drawn as it always was).
//!
//! **The reticle.** The cockpit model makes the glass a collimating `ShaderMaterial` (hueysight.js `FRAG`), which the
//! importer does not draw (model.rs maps it to a plain surface). Here that glass gets [`ReticleMaterial`]
//! (reticle.wgsl: the JS's shader ported), fed each frame with the helicopter's rotation, the sight line's frame and
//! the lamp (the cockpit's own `uniforms.lamp`: lit when the sight is down and its lamp on, at the rheostat's
//! brilliance).
//!
//! **The sight line** (a native departure): the port's reticle is harmonised for the source's rockets (105 m/s,
//! 250 m: 14 mil below the rocket line). On real rounds the elevation drum is set for the weapon the pilot last
//! fired, as FM 1-140 has the sight set for the weapon in use, each harmonised at about half its effective range
//! (FM 1-140 E-3):
//! - **ROCKETS**: the FFAR's point of impact at 1,500 m fired in a hover (`ngc_air::hueysight::sight_line_for` on
//!   `Scale::Real`): 84 mil below the rocket line;
//! - **GUN**: the M80's point of impact at `GUN_HARMONY` (550 m: half the M60D's 1,100 m) fired in a hover from
//!   where the game fires it (5 m ahead of her centre along the airframe's axis);
//! - **the elevation knob**: `,` and `.` set the drum for a shorter or longer range (range.rs `ROCKET_RANGES`,
//!   `GUN_RANGES`), as the XM60's elevation knob is set from the card on its bracket: a fixed line puts the M60D's
//!   rounds 158 m short at 1,000 m and the rockets 1,160 m short at 3,000 m (the findings' range table).
//!
//! `ngc_models_air::hueysight::harmonise_huey_sight` (this job's function there) moves the mount and the reticle's
//! frame onto that line as `build_huey_sight` does for its own.

pub use crate::range::{Drum, bore_at, depression_mil_at, eye};
use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::{Shader, ShaderRef};
use ngc_core::three::Vector3;

/// The lamp's gain in the HDR picture (reticle.wgsl).
pub const LAMP_GAIN: f32 = 3.0;

const RETICLE_SHADER: Handle<Shader> = uuid_handle!("6a1f0c52-7d0e-4b6e-9a55-1980a17e00a1");

/// The uniforms of `reticle.wgsl`.
#[derive(ShaderType, Debug, Clone, Copy, Default)]
pub struct ReticleParams {
    pub to_local_x: Vec4,
    pub to_local_y: Vec4,
    pub to_local_z: Vec4,
    pub bore: Vec4,
    pub right: Vec4,
    pub up: Vec4,
    /// rgb the lamp's colour, a the lamp
    pub color: Vec4,
    /// x the glass's tint, y the lamp's gain
    pub p0: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct ReticleMaterial {
    #[uniform(0)]
    pub r: ReticleParams,
}

impl Material for ReticleMaterial {
    fn fragment_shader() -> ShaderRef {
        RETICLE_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

pub struct ReticlePlugin;

impl Plugin for ReticlePlugin {
    fn build(&self, app: &mut App) {
        let shader = Shader::from_wgsl(include_str!("reticle.wgsl"), "ngc1980/reticle.wgsl");
        let _ = app.world_mut().resource_mut::<Assets<Shader>>().insert(&RETICLE_SHADER, shader);
        app.add_plugins(MaterialPlugin::<ReticleMaterial>::default());
    }
}

/// The drum and the glass's material, once it has been swapped in.
#[derive(Resource, Default)]
pub struct Reticle {
    pub drum: Drum,
    /// the drum's setting for each weapon (m; 0 = its harmony range): `[rockets, gun]`
    pub setting: [f64; 2],
    /// the drum and setting the mount was last harmonised to
    set: Option<(Drum, f64)>,
    material: Option<Handle<ReticleMaterial>>,
    /// the door gun's rounds and the rockets fired, as last seen (the drum follows the trigger)
    seen: (u32, u32),
    /// what was drawn: the drum's turns, the frames lit
    pub turns: u32,
    pub lit_frames: u64,
    /// the rocket selector, and the rockets count a press of G stops at (single, pair)
    pub sel: RocketSel,
    stop_at: Option<u32>,
    /// G was let go by the selector and is held down still: kept let go until the key comes up
    latched: bool,
    /// for the report: presses of G cut short by the selector
    pub cut: u32,
}

/// The rocket selector (the pilot's armament panel: one rocket a press, a pair, or a ripple as long as G is held at
/// the pods' 5 a second): a native departure, the JS ripples while G is held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RocketSel {
    Single,
    Pair,
    /// the JS's: as long as G is held
    #[default]
    Ripple,
}

impl RocketSel {
    pub fn label(self) -> &'static str {
        match self {
            RocketSel::Single => "SINGLE",
            RocketSel::Pair => "PAIR",
            RocketSel::Ripple => "RIPPLE",
        }
    }
    fn next(self) -> RocketSel {
        match self {
            RocketSel::Single => RocketSel::Pair,
            RocketSel::Pair => RocketSel::Ripple,
            RocketSel::Ripple => RocketSel::Single,
        }
    }
}

/// Before the Huey's frame (huey.rs `fly`), after the controls are read (binds.rs `read`, PreUpdate): C turns the
/// selector (the proposed binding: ROCKET SELECTOR, C, not yet in the bindings table); on SINGLE or PAIR the
/// ROCKETS action (G, or whatever the table binds it to, the stick's button included) is taken back once that many
/// rockets have left since it was pressed, and kept back until it is let go, so the game's ripple (one every 0.2 s
/// while it is held, hueygame.rs) stops there.
pub fn rockets(
    reticle: Option<ResMut<Reticle>>,
    flight: Option<ResMut<crate::huey::Flight>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut ctl: ResMut<crate::binds::Ctl>,
    active: Option<Res<crate::drive::Active>>,
) {
    let (Some(mut rt), Some(mut fl)) = (reticle, flight) else { return };
    if !crate::drive::in_huey(active) {
        return;
    }
    let act = crate::binds::Act::Rockets;
    // the action, or the stick's rocket button as the game reads it (heli.rs: `out.rocket = st.actions.missile`)
    let held = ctl.held(act) || ctl.st.actions.is_some_and(|a| a.missile);
    if !held {
        rt.latched = false;
    }
    if keys.just_pressed(KeyCode::KeyC) && !modified(&keys) {
        rt.sel = rt.sel.next();
        (rt.stop_at, rt.latched) = (None, false);
        fl.said = (format!("ROCKETS  -  {}", rt.sel.label()), 2.0);
    }
    let fired = fl.tally.rockets;
    let n = match rt.sel {
        RocketSel::Single => 1,
        RocketSel::Pair => 2,
        RocketSel::Ripple => return,
    };
    let i = crate::binds::Binds::index(act);
    let take_back = |ctl: &mut crate::binds::Ctl| {
        if let Some(h) = ctl.held.get_mut(i) {
            *h = false;
        }
        if let Some(a) = ctl.st.actions.as_mut() {
            a.missile = false;
        }
    };
    if rt.latched {
        take_back(&mut ctl);
        return;
    }
    if ctl.pressed(act) || (held && rt.stop_at.is_none()) {
        rt.stop_at = Some(fired + n);
    }
    if held && rt.stop_at.is_some_and(|s| fired >= s) {
        take_back(&mut ctl);
        (rt.stop_at, rt.latched) = (None, true);
        rt.cut += 1;
    }
}

/// A modifier is held (Ctrl, Shift, Alt: the bindings' chords, e.g. Right Ctrl + `.` trims the nose up).
fn modified(keys: &ButtonInput<KeyCode>) -> bool {
    keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::ShiftLeft,
        KeyCode::ShiftRight,
        KeyCode::AltLeft,
        KeyCode::AltRight,
    ])
}

impl Reticle {
    /// The range the drum is set to for `drum` (m).
    pub fn range_of(&self, drum: Drum) -> f64 {
        let r = self.setting[drum as usize];
        if r > 0.0 { r } else { drum.harmony() }
    }
    /// For the report.
    pub fn summary(&self) -> String {
        let (r, g) = (self.range_of(Drum::Rockets), self.range_of(Drum::Gun));
        format!(
            "huey reticle (real rounds): drum on {} (ROCKETS {:.0} m: {:.1} mil below her axis; GUN {:.0} m: {:.1} mil), turned {} times, lit {} frames; rocket selector {}, {} presses of G cut short\n",
            self.drum.label(),
            r,
            depression_mil_at(Drum::Rockets, r),
            g,
            depression_mil_at(Drum::Gun, g),
            self.turns,
            self.lit_frames,
            self.sel.label(),
            self.cut
        )
    }
}

/// Once a frame after the cockpit's animation (huey.rs `animate`): the drum follows the trigger, `,` and `.` turn
/// its range shorter and longer (the XM60's elevation knob: a native departure, the JS's sight has one fixed line),
/// the mount is harmonised to its line, the glass is drawn with the reticle.
#[allow(clippy::too_many_arguments)]
pub fn frame(
    mut commands: Commands,
    reticle: Option<ResMut<Reticle>>,
    flight: Option<ResMut<crate::huey::Flight>>,
    visual: Option<ResMut<crate::huey::HueyVisual>>,
    keys: Res<ButtonInput<KeyCode>>,
    active: Option<Res<crate::drive::Active>>,
    children: Query<&Children>,
    with_model: Query<(), With<MeshMaterial3d<crate::model::ModelMaterial>>>,
    mut materials: ResMut<Assets<ReticleMaterial>>,
) {
    let (Some(mut rt), Some(mut fl), Some(mut vis)) = (reticle, flight, visual) else { return };
    // the drum follows the trigger: the door gun or the rockets, whichever fired last
    let (rounds, rockets) = (fl.tally.rounds, fl.tally.rockets);
    if rockets > rt.seen.1 {
        rt.drum = Drum::Rockets;
    } else if rounds > rt.seen.0 {
        rt.drum = Drum::Gun;
    }
    rt.seen = (rounds, rockets);
    // the elevation knob (the proposed bindings: SIGHT RANGE - / +, `,` and `.`, not yet in the bindings table), in
    // the Huey only, never with a modifier (Right Ctrl + `,` `.` trim her)
    let turn = i32::from(keys.just_pressed(KeyCode::Period)) - i32::from(keys.just_pressed(KeyCode::Comma));
    if turn != 0 && !modified(&keys) && crate::drive::in_huey(active) {
        let d = rt.drum;
        let r = d.step(rt.range_of(d), turn);
        rt.setting[d as usize] = r;
        fl.said = (format!("SIGHT ELEVATION  -  {} {:.0} M  ({:.0} MIL)", d.label(), r, depression_mil_at(d, r)), 2.0);
    }
    let want = (rt.drum, rt.range_of(rt.drum));
    if rt.set != Some(want) {
        let (model, sight) = vis.sight_mut();
        ngc_models_air::hueysight::harmonise_huey_sight(model, sight, eye(), bore_at(want.0, want.1));
        if rt.set.is_some() {
            rt.turns += 1;
        }
        rt.set = Some(want);
    }
    // the glass's material, once: its mesh part under the glass's object
    if rt.material.is_none() {
        let Some(glass) = vis.glass_entity() else { return };
        let Ok(kids) = children.get(glass) else { return };
        let parts: Vec<Entity> = kids.iter().filter(|e| with_model.contains(*e)).collect();
        if parts.is_empty() {
            return;
        }
        let h = materials.add(ReticleMaterial { r: ReticleParams::default() });
        for e in parts {
            commands
                .entity(e)
                .remove::<MeshMaterial3d<crate::model::ModelMaterial>>()
                .insert(MeshMaterial3d(h.clone()));
        }
        rt.material = Some(h);
    }
    let (_, sight) = vis.sight_mut();
    let u = sight.uniforms;
    let q = fl.sim.q;
    let to_local = Mat3::from_quat(Quat::from_xyzw(q.x as f32, q.y as f32, q.z as f32, q.w as f32).inverse());
    let v4 = |v: Vector3| Vec4::new(v.x as f32, v.y as f32, v.z as f32, 0.0);
    let lamp = u.lamp as f32;
    if lamp > 0.0 {
        rt.lit_frames += 1;
    }
    let p = ReticleParams {
        to_local_x: to_local.x_axis.extend(0.0),
        to_local_y: to_local.y_axis.extend(0.0),
        to_local_z: to_local.z_axis.extend(0.0),
        bore: v4(u.bore),
        right: v4(u.right),
        up: v4(u.up),
        color: Vec4::new(u.color.r as f32, u.color.g as f32, u.color.b as f32, lamp),
        p0: Vec4::new(u.glass as f32, LAMP_GAIN, 0.0, 0.0),
    };
    if let Some(h) = &rt.material
        && let Some(mut m) = materials.get_mut(h)
    {
        m.r = p;
    }
}
