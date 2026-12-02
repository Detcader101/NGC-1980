//! The player's own rounds on screen when no war takes them (`NGC_ROUNDS=real` only; with the default nothing of
//! this exists: no resource, no entity, no system does anything). shots.rs flies them; this draws them, makes their
//! impacts' effects and sounds, and writes what they did into the report.
//!
//! - **A tracer** is a streak `scale::streak(speed)` long (what the eye keeps of a thirtieth of a second of its
//!   flight: 28 m out of the M60D's muzzle, 10 m at 1,000 m) along its velocity, its head at the round, drawn until
//!   it burns out (shots.rs `burn_time`: the M62 at 1.82 s). It is drawn by fxdraw.rs's one streak for every round
//!   in the game (`Effects::push_streak`: a white-hot core in a red-orange glow, at least `fxdraw::STREAK_PX` wide
//!   and, seen end-on, `fxdraw::DOT_PX` long). Ball rounds between tracers are not drawn.
//! - **A rocket**: its body (70 mm x 1.4 m, olive drab) always; while the motor burns (1.62 s) its flame behind it
//!   (`Effects::push_streak`) and a smoke trail laid along its path (fx.js `trail` every [`SMOKE_EVERY`] m); after burnout a dark body only.
//! - **A bomb**: its body (273 mm x 2.2 m), not lit.
//! - **The impact** at the real point of impact: fx.js `impact` (dust, or a splash on the sea) for the door gun's
//!   rounds, a small burst for the M61's 20 mm HEI, the war's rocket and bomb explosions (warfire.rs's sizes). Their
//!   sound: the rockets' and bombs' blasts and the HEI's cracks through ngc-audio's `weight.blast`, late by their
//!   distance (d / 340 m/s) and dulled by the air between (sound.rs `Sound::blast_at`, this job's one method there).
//!   A 7.62 mm ball's strike makes no sound at a door gun's ranges.

use crate::huey::Ground;
use crate::model::{ModelMaterial, model_material_of};
use crate::shots::{Fire, Impact, Surface, Weapon};
use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use ngc_core::rng::Mulberry32;
use ngc_core::three::Vector3;
use ngc_fx::Host;
use ngc_fx::fx::{ExplodeOpts, Follow, Impact as FxImpact};
use ngc_sim::PlayerShot;

/// A burning rocket's smoke: one puff every this many metres of its path.
pub const SMOKE_EVERY: f64 = 5.0;
/// Impacts farther than this from the camera make no effect (the war's flash distance).
pub const FX_FAR: f64 = 4000.0;

/// What a round is drawn as.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// a rocket's body, a bomb's body (lit by the sun, not self-lit)
    Body,
    BombBody,
}

/// The pool, the flight, the counts.
#[derive(Resource)]
pub struct ShotsDraw {
    pub fire: Fire,
    mesh: Handle<Mesh>,
    mats: HashMap<u8, Handle<ModelMaterial>>,
    pool: Vec<Entity>,
    dice: Mulberry32,
    /// the ship as the rounds strike her deck (refreshed from carrier.rs each frame)
    deck: Option<crate::jetworld::Deck>,
    /// each burning rocket's path since its last puff (m), by id
    smoke: HashMap<u64, f64>,
    /// the last frame's streaks / bodies drawn, the most at once
    pub drawn: usize,
    pub most_drawn: usize,
    /// the tracers' longest streak drawn (m) and the longest a tracer was seen burning (s)
    pub longest: f64,
    pub burned: f64,
    /// effects made by kind; blasts heard
    made: HashMap<&'static str, usize>,
    pub heard: usize,
    /// the M61's last crack heard (s on the clock): at most one each 50 ms
    crack_t: f64,
    clock: f64,
    /// every impact of the run (for the report: the first ones and the farthest)
    pub log: Vec<Impact>,
    /// the range check (`--range`), placed at its first frame
    pub range: Option<crate::range::Range>,
    range_tried: bool,
}

/// The program's ground (main.js `groundY` with her deck): what a round strikes.
struct Floor<'a> {
    zone: &'a mut ngc_war::SimZone,
    deck: Option<&'a crate::jetworld::Deck>,
}
impl Surface for Floor<'_> {
    fn floor(&mut self, x: f64, z: f64) -> f64 {
        let g = self.zone.exact(x, z).max(0.0);
        self.deck.map_or(g, |d| g.max(d.deck_y(x, z)))
    }
    fn wet(&mut self, x: f64, z: f64) -> bool {
        self.zone.exact(x, z) <= 0.0 && !self.deck.is_some_and(|d| d.deck_y(x, z) > -1e8)
    }
}

/// The effects' host over the program's ground (as fxdraw.rs's and warfire.rs's own, which are private there).
struct FxHost<'a>(&'a Ground);
impl FxHost<'_> {
    fn h(&self, x: f64, z: f64) -> f64 {
        self.0.0.lock().map(|mut zone| zone.exact(x, z)).unwrap_or(0.0)
    }
}
impl Host for FxHost<'_> {
    fn ground_y(&self, x: f64, z: f64) -> f64 {
        self.h(x, z).max(0.0)
    }
    fn is_water(&self, x: f64, z: f64) -> bool {
        self.h(x, z) <= 0.0
    }
    fn normal_at(&self, x: f64, z: f64) -> Vector3 {
        if self.is_water(x, z) {
            return Vector3::new(0.0, 1.0, 0.0);
        }
        let e = 1.5;
        Vector3::new(self.h(x - e, z) - self.h(x + e, z), 2.0 * e, self.h(x, z - e) - self.h(x, z + e)).normalize()
    }
    fn follow(&self, _key: u64) -> Option<Follow> {
        None
    }
}

fn mat(rgb: u32, glow: f64, lit: bool) -> ngc_geo::Material {
    let c = ngc_core::three::Color::from_hex(rgb as f64);
    ngc_geo::Material {
        kind: if lit { ngc_geo::MaterialKind::Standard } else { ngc_geo::MaterialKind::Basic },
        color: c,
        emissive: c,
        emissive_intensity: glow,
        roughness: 0.7,
        ..ngc_geo::Material::default()
    }
}

/// Startup, after the crafts and the effects: the pool's mesh and materials, on `Scale::Real` only.
pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ModelMaterial>>,
    carrier: Option<Res<crate::carrier::Carrier>>,
) {
    if !crate::scale::rounds().real() {
        return;
    }
    let none = HashMap::default();
    let mut mats = HashMap::default();
    // the bodies olive drab and dark (the tracers and the motor's flame: fxdraw.rs's streaks)
    for (look, m) in [(Look::Body, mat(0x3c4232, 0.0, true)), (Look::BombBody, mat(0x4a4e3c, 0.0, true))] {
        mats.insert(look as u8, materials.add(model_material_of(&m, &none)));
    }
    // the Huey's reflex sight on the same rounds (reticle.rs)
    commands.insert_resource(crate::reticle::Reticle::default());
    commands.insert_resource(ShotsDraw {
        fire: Fire::default(),
        mesh: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        mats,
        pool: Vec::new(),
        dice: Mulberry32::new(0x1980_0a7d),
        deck: carrier.map(|c| crate::jetworld::Deck::new(c.at, c.ship())),
        smoke: HashMap::default(),
        drawn: 0,
        most_drawn: 0,
        longest: 0.0,
        burned: 0.0,
        made: HashMap::default(),
        heard: 0,
        crack_t: -1.0,
        clock: 0.0,
        log: Vec::new(),
        range: None,
        range_tried: false,
    });
}

/// The crafts' shots since the last frame, as the war would take them (war.rs `take_shots`): the Huey's, the
/// Hornet's, the Tomcat's. Missiles, flares and chaff are not flown here (they need the war's targets).
fn take(list: Vec<PlayerShot>, fire: &mut Fire) {
    let v3 = |a: [f64; 3]| Vector3::new(a[0], a[1], a[2]);
    for s in list {
        match s {
            PlayerShot::Bullet { p, v } => fire.shoot(Weapon::DoorGun, v3(p), v3(v)),
            PlayerShot::Rocket { p, v } => fire.shoot(Weapon::Rocket, v3(p), v3(v)),
            PlayerShot::Bomb { p, v } => fire.shoot(Weapon::Bomb, v3(p), v3(v)),
            PlayerShot::JetGun { p, v } => fire.shoot(Weapon::M61, v3(p), v3(v)),
            _ => 0,
        };
    }
}

/// Once a frame, after the crafts have flown and before the effects step: take the shots, fly them, end them where
/// they strike, draw them.
#[allow(clippy::too_many_arguments)]
pub fn frame(
    mut commands: Commands,
    draw: Option<ResMut<ShotsDraw>>,
    huey: Option<NonSendMut<crate::hueyworld::HueyHost>>,
    jet: Option<NonSendMut<crate::jet::JetGame>>,
    tomcat: Option<NonSendMut<crate::tomcat::TomcatGame>>,
    war: Option<NonSend<crate::war::WarHost>>,
    (ground, carrier, time): (Res<Ground>, Option<Res<crate::carrier::Carrier>>, Res<Time>),
    (mut effects, sound): (Option<ResMut<crate::fxdraw::Effects>>, Option<ResMut<crate::sound::Sound>>),
    cam: Single<&Transform, crate::MainCam>,
    mut bodies: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<ModelMaterial>), Without<Camera3d>>,
) {
    let Some(mut draw) = draw else { return };
    let d = &mut *draw;
    // with the war, the war flies and draws them (war.rs, warfire.rs)
    if war.is_none() {
        if let Some(mut h) = huey {
            take(std::mem::take(&mut h.st.shots), &mut d.fire);
        }
        if let Some(mut j) = jet {
            take(std::mem::take(&mut j.host.st.shots), &mut d.fire);
        }
        // (the TOMCAT's too: since the war's third pass war.rs `take_shots` takes hers as it takes the HORNET's)
        if let Some(mut t) = tomcat {
            take(std::mem::take(&mut t.host.st.shots), &mut d.fire);
        }
    }
    let dt = time.delta_secs_f64().min(0.1);
    d.clock += dt;
    if let (Some(deck), Some(c)) = (d.deck.as_mut(), carrier.as_ref()) {
        deck.refresh(c.ship());
    }
    // ---- the flight: the smoke laid along each burning rocket's path this frame needs where it was
    let before: Vec<(u64, Vector3, bool)> =
        d.fire.shots.iter().filter(|s| s.weapon == Weapon::Rocket).map(|s| (s.id, s.p, s.burning())).collect();
    {
        let Ok(mut zone) = ground.0.lock() else { return };
        let mut floor = Floor { zone: &mut zone, deck: d.deck.as_ref() };
        d.fire.step(dt, &mut floor);
    }
    let cam_tf = *cam;
    let eye = cam_tf.translation;
    let far = |p: Vector3| (Vec3::new(p.x as f32, p.y as f32, p.z as f32) - eye).length() as f64;

    // ---- the effects: rockets' smoke, the impacts
    let impacts = std::mem::take(&mut d.fire.impacts);
    if let Some(effects) = effects.as_mut() {
        let fx = &mut effects.fx;
        let host = FxHost(&ground);
        let dice = &mut d.dice;
        for (id, p0, burning) in &before {
            if !burning {
                d.smoke.remove(id);
                continue;
            }
            let Some(s) = d.fire.shots.iter().find(|s| s.id == *id) else { continue };
            if far(s.p) > crate::warfire::TRAIL_FAR {
                continue;
            }
            // a puff every SMOKE_EVERY m of the path this frame (the trail's own spacing), at most 24 a frame
            let seg = p0.distance_to(s.p);
            let acc = d.smoke.entry(*id).or_insert(SMOKE_EVERY);
            let mut along = SMOKE_EVERY - *acc;
            let mut n = 0;
            while along <= seg && n < 24 {
                let q = Vector3::lerp_vectors(*p0, s.p, if seg > 0.0 { along / seg } else { 1.0 });
                fx.trail(dice, q.x, q.y, q.z, 0.7);
                along += SMOKE_EVERY;
                n += 1;
            }
            *acc = seg - (along - SMOKE_EVERY);
            *d.made.entry("smoke").or_default() += n;
        }
        for i in &impacts {
            if far(i.p) > FX_FAR {
                continue;
            }
            let (x, y, z) = (i.p.x, i.p.y, i.p.z);
            let o = |debris: f64| ExplodeOpts { debris: Some(debris), ..ExplodeOpts::default() };
            match i.weapon {
                Weapon::DoorGun => {
                    fx.impact(dice, &host, x, y, z, if i.wet { FxImpact::Water } else { FxImpact::Ground });
                    *d.made.entry("impact").or_default() += 1;
                }
                Weapon::M61 => {
                    // the 20 mm HEI bursts: the war's bullet impact and a small flash
                    fx.impact(dice, &host, x, y, z, if i.wet { FxImpact::Water } else { FxImpact::Ground });
                    fx.flash(dice, x, y + 0.3, z, 0.25);
                    *d.made.entry("HEI burst").or_default() += 1;
                }
                Weapon::Rocket => {
                    fx.explode(dice, &host, x, y, z, 1.1, &o(2.0));
                    *d.made.entry("rocket burst").or_default() += 1;
                }
                Weapon::Bomb => {
                    let opts = ExplodeOpts {
                        debris: Some(8.0),
                        crater: Some(3.6),
                        fire: Some(if i.wet { 0.0 } else { 20.0 }),
                        ..ExplodeOpts::default()
                    };
                    fx.explode(dice, &host, x, y, z, 2.8, &opts);
                    *d.made.entry("bomb burst").or_default() += 1;
                }
            }
        }
    }
    // ---- their sound, late by the distance
    if let Some(mut sound) = sound {
        for i in &impacts {
            let size = match i.weapon {
                Weapon::Rocket => 1.1,
                Weapon::Bomb => 2.8,
                Weapon::M61 if d.clock - d.crack_t >= 0.05 => {
                    d.crack_t = d.clock;
                    0.3
                }
                _ => continue,
            };
            if sound.blast_at(cam_tf, [i.p.x, i.p.y, i.p.z], size) {
                d.heard += 1;
            }
        }
    }
    d.log.extend(impacts.iter().copied());
    if let Some(r) = d.range.as_mut() {
        r.hits.extend(impacts.iter().filter(|i| i.weapon == r.weapon).copied());
    }

    // ---- the streaks and the bodies
    let mut list: Vec<(Vec3, Vec3, f32, f32, Look)> = Vec::new();
    for s in &d.fire.shots {
        let at = Vec3::new(s.p.x as f32, s.p.y as f32, s.p.z as f32);
        let sp = s.v.length();
        let dir = if sp > 1e-3 { Vec3::new(s.v.x as f32, s.v.y as f32, s.v.z as f32) / sp as f32 } else { Vec3::NEG_Z };
        match s.weapon {
            // fx-streaks (the effects agent): a tracer and a motor's flame are fxdraw.rs's one round streak
            Weapon::DoorGun | Weapon::M61 if s.lit() => {
                let len = (crate::scale::streak(sp) as f32).max(1.0);
                // the M62's trace burns red-orange (strontium), the 20 mm's a little yellower and wider
                let (col, w) = if s.weapon == Weapon::M61 {
                    ([1.0, 0.54, 0.25, 1.0], 0.3)
                } else {
                    ([1.0, 0.42, 0.19, 1.0], 0.22)
                };
                if let Some(e) = effects.as_mut() {
                    e.push_streak(at, dir, len, col, w);
                }
                d.longest = d.longest.max(len as f64);
                d.burned = d.burned.max(s.t);
            }
            Weapon::Rocket => {
                list.push((at, dir, 1.4, 0.07, Look::Body));
                if s.lit()
                    && let Some(e) = effects.as_mut()
                {
                    // the flame: from the nozzle back, longer as the speed grows (what a thirtieth of a second shows)
                    let len = (crate::scale::streak(sp) as f32).clamp(2.0, 12.0);
                    e.push_streak(at - dir * 1.4, dir, len, [1.0, 0.94, 0.78, 1.0], 0.35);
                }
            }
            // (end fx-streaks)
            Weapon::Bomb => list.push((at, dir, 2.2, 0.27, Look::BombBody)),
            _ => {}
        }
    }
    while d.pool.len() < list.len() {
        let e = commands
            .spawn((
                Mesh3d(d.mesh.clone()),
                MeshMaterial3d(d.mats[&(Look::Body as u8)].clone()),
                Transform::default(),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id();
        d.pool.push(e);
    }
    for (k, &e) in d.pool.iter().enumerate() {
        let Ok((mut tf, mut vis, mut m)) = bodies.get_mut(e) else { continue };
        let Some(&(head, dir, len, w, look)) = list.get(k) else {
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
            continue;
        };
        // the streak trails behind the round: its centre half a length back
        *tf = Transform::from_translation(head - dir * (len * 0.5))
            .looking_to(dir, if dir.y.abs() > 0.99 { Vec3::X } else { Vec3::Y })
            .with_scale(Vec3::new(w, w, len));
        let want = &d.mats[&(look as u8)];
        if m.0 != *want {
            m.0 = want.clone();
        }
        if *vis != Visibility::Inherited {
            *vis = Visibility::Inherited;
        }
    }
    d.drawn = list.len();
    d.most_drawn = d.most_drawn.max(list.len());
}

impl ShotsDraw {
    /// For the report of a `--shot` run.
    pub fn summary(&self) -> String {
        let mut s = self.fire.summary();
        let mut made: Vec<String> = self.made.iter().map(|(k, n)| format!("{k} {n}")).collect();
        made.sort();
        s.push_str(&format!(
            "player rounds drawn: {} now (the most {}), the longest tracer streak {:.1} m, a tracer seen burning to {:.2} s; effects: {}; blasts heard {}\n",
            self.drawn,
            self.most_drawn,
            self.longest,
            self.burned,
            if made.is_empty() { "none".to_string() } else { made.join(", ") },
            self.heard
        ));
        // the impacts: each weapon's first three and its farthest, with the time of flight and the distance flown
        for w in [Weapon::DoorGun, Weapon::Rocket, Weapon::Bomb, Weapon::M61] {
            let mine: Vec<&Impact> = self.log.iter().filter(|i| i.weapon == w).collect();
            if mine.is_empty() {
                continue;
            }
            let line = |i: &Impact| {
                format!(
                    "x {:.1} y {:.1} z {:.1}, {:.0} m from the muzzle after {:.2} s at {:.0} m/s{}",
                    i.p.x,
                    i.p.y,
                    i.p.z,
                    i.p.distance_to(i.from),
                    i.t,
                    i.speed,
                    if i.wet { " (sea)" } else { "" }
                )
            };
            let far = mine.iter().max_by(|a, b| a.p.distance_to(a.from).total_cmp(&b.p.distance_to(b.from))).unwrap();
            s.push_str(&format!("  {} impacts: {}", w.name(), mine.len()));
            for i in mine.iter().take(3) {
                s.push_str(&format!("; {}", line(i)));
            }
            s.push_str(&format!("; the farthest {}\n", line(far)));
        }
        if let Some(r) = &self.range {
            s.push_str(&r.report());
        } else if self.range_tried {
            s.push_str("range: no place found for the check\n");
        }
        s
    }
}

/// The frame the range check starts firing at (after the warm-up's first frames: the pose has held a while).
pub const RANGE_FIRE: u32 = 300;

/// `--range gun:600 | rockets:1500` (range.rs): at its first frame the check is placed and its trigger presses are
/// added to the run's scripted keys (the door gun held from [`RANGE_FIRE`] on; a rocket every 90 frames); then,
/// before every frame of the game, the Huey is held in her hover with her sight on the pad.
pub fn range_pose(
    mut args: ResMut<crate::Args>,
    draw: Option<ResMut<ShotsDraw>>,
    reticle: Option<ResMut<crate::reticle::Reticle>>,
    host: Option<NonSendMut<crate::hueyworld::HueyHost>>,
    ground: Res<Ground>,
) {
    let (Some(mut d), Some(mut host)) = (draw, host) else { return };
    let Some(spec) = args.range.clone() else { return };
    if !d.range_tried {
        d.range_tried = true;
        // `weapon:dist`, the drum at its harmony range; `weapon:dist:set`, the drum set for the nearest range to dist
        let mut part = spec.split(':');
        let what = part.next().unwrap_or("gun").trim().to_string();
        let dist: f64 = part.next().and_then(|v| v.trim().parse().ok()).unwrap_or(600.0);
        let set = part.next().is_some_and(|v| v.trim() == "set");
        let (weapon, drum) = match what.as_str() {
            "rockets" | "rocket" => (Weapon::Rocket, crate::reticle::Drum::Rockets),
            _ => (Weapon::DoorGun, crate::reticle::Drum::Gun),
        };
        let setting = if set { drum.nearest(dist) } else { drum.harmony() };
        if let Some(mut rt) = reticle {
            rt.drum = drum;
            rt.setting[drum as usize] = setting;
        }
        let Ok(mut zone) = ground.0.lock() else { return };
        let pad = zone.pads[0];
        let target = Vector3::new(pad.x, zone.exact(pad.x, pad.z).max(0.0), pad.z);
        let mut floor = Floor { zone: &mut zone, deck: d.deck.as_ref() };
        d.range = crate::range::Range::place(
            weapon,
            dist,
            crate::reticle::bore_at(drum, setting),
            crate::reticle::eye(),
            target,
            &mut floor,
        );
        if let Some(r) = d.range.as_mut() {
            r.setting = setting;
        }
        let last = RANGE_FIRE + args.frames + 200;
        match weapon {
            Weapon::Rocket => {
                let mut f = RANGE_FIRE;
                while f < last {
                    args.press.push((f, f, KeyCode::KeyG));
                    f += 90;
                }
            }
            _ => args.press.push((RANGE_FIRE, last, KeyCode::KeyF)),
        }
    }
    if let Some(r) = d.range.as_mut() {
        r.hold(&mut host.game.h);
    }
}
