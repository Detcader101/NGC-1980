//! `--fxtest <kind>[:metres[:age]]`: the effects without a war. One kind of effect is fired on a loop at a spot
//! `metres` (default 30) in front of a free camera, so that every picture of an effect and its frame time do not depend
//! on a battle happening. Every call is ngc-fx's (fx.js's recipes, as the game's callers make them).
//!
//! Kinds: `explode` (a 105 mm shell: `fx.hit('shell105')`, every 7 s), `bomb` (a Mk 82, every 12 s: it leaves a fire),
//! `impact` (bursts of rounds into the ground), `water` (rounds into the sea, and a shell bursting in it every 9 s),
//! `muzzle` (a machine gun firing across the view: flashes, tracers, brass), `cannon` (a 105 mm gun every 4 s),
//! `wreck` (a burning wreck: `fx.hit('wreck')`, burning 70 s), `trail` (a missile crossing the view, its smoke trail
//! and motor), `flak` (bursts overhead), `tracer` (a long burst of tracer crossing the view), `battle` (a shell every
//! 7 s beside a burning wreck: the cost case), `all` (every land kind at once, side by side), `none` (nothing: the
//! cost of the effects with nothing spawned, from the same view).
//!
//! The camera: `--cam` when given (the spot is `metres` along its line of sight, on the ground); otherwise placed by
//! itself, eye high on HOME ISLAND near the pad looking over open ground (`water`: at the nearest shore, looking out
//! to sea). With `--autofly` the camera flies slowly through the spot and back (through the smoke).
//!
//! In a `--shot` run the effects are stepped 1/60 s a frame (the same picture at any frame rate) and the loop is
//! timed so that a firing falls `age` seconds (default 0.4) before the picture.

use crate::fxdraw::{Effects, FxHost};
use crate::huey::Ground;
use bevy::prelude::*;
use ngc_core::dice::Dice;
use ngc_fx::fx::{ExplodeOpts, Impact};
use ngc_fx::{Fx, Host};

/// The step of a test run with a picture (s).
const STEP: f64 = 1.0 / 60.0;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Explode,
    Bomb,
    Impact,
    Water,
    Muzzle,
    Cannon,
    Wreck,
    Trail,
    Flak,
    Tracer,
    Battle,
    All,
    None,
}

impl Kind {
    fn parse(s: &str) -> Option<Kind> {
        Some(match s {
            "explode" => Kind::Explode,
            "bomb" => Kind::Bomb,
            "impact" => Kind::Impact,
            "water" => Kind::Water,
            "muzzle" => Kind::Muzzle,
            "cannon" => Kind::Cannon,
            "wreck" => Kind::Wreck,
            "trail" => Kind::Trail,
            "flak" => Kind::Flak,
            "tracer" => Kind::Tracer,
            "battle" => Kind::Battle,
            "all" => Kind::All,
            "none" => Kind::None,
            _ => return None,
        })
    }
    /// The loop's period (s).
    fn period(self) -> f64 {
        match self {
            Kind::Explode | Kind::Battle | Kind::All => 7.0,
            Kind::Bomb => 12.0,
            Kind::Impact | Kind::Muzzle => 2.0,
            Kind::Water => 9.0,
            Kind::Cannon => 4.0,
            Kind::Wreck => 80.0,
            Kind::Trail => 6.0,
            Kind::Flak => 1.2,
            Kind::Tracer => 3.0,
            Kind::None => 1e9,
        }
    }
}

/// A round in flight: drawn each frame as fx.js's tracer, an impact where it meets the ground.
struct Round {
    p: Vec3,
    v: Vec3,
    life: f64,
    col: Option<[f64; 3]>,
    own: bool,
    /// a missile: a smoke trail (a puff every 0.4 m)
    trail: bool,
}

/// The test's state.
#[derive(Resource)]
pub struct FxTest {
    kind: Kind,
    /// the spot on the ground, the camera's horizontal forward and right at the start
    spot: Vec3,
    fwd: Vec3,
    right: Vec3,
    cam0: Vec3,
    dist: f32,
    dolly: bool,
    clock: f64,
    /// the next firing, and a burst's rounds still to fire
    next: f64,
    burst: (u32, f64),
    rounds: Vec<Round>,
    /// metres of a missile's path to the next puff of its trail
    trail_t: f64,
    fired: u32,
    last: f64,
    start: bool,
}

fn dice_v(d: &mut dyn Dice, a: f32) -> f32 {
    (d.random() as f32 * 2.0 - 1.0) * a
}

/// Startup, after fxdraw.rs's `init`: the camera and the spot.
pub fn init(
    mut commands: Commands,
    args: Res<crate::Args>,
    ground: Res<Ground>,
    mut effects: ResMut<Effects>,
    mut cam: Single<(&mut Transform, &mut crate::FlyCamera), crate::MainCam>,
) {
    let Some(spec) = args.fxtest.clone() else { return };
    let mut it = spec.split(':');
    let name = it.next().unwrap_or("explode");
    let Some(kind) = Kind::parse(name) else {
        effects.note = format!("fxtest: unknown kind {name}\n");
        return;
    };
    let dist: f32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(30.0);
    let age: f64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.4);
    let host = FxHost(&ground);
    let gy = |x: f32, z: f32| host.ground_y(x as f64, z as f64) as f32;
    let (tf, fly) = &mut *cam;
    if args.cam.is_none() {
        let (eye, dir) = place(&host, kind == Kind::Water, dist);
        let spot = eye + dir * dist;
        let spot = Vec3::new(spot.x, gy(spot.x, spot.z), spot.z);
        **tf = Transform::from_translation(eye).looking_at(spot + Vec3::Y * (2.5 + dist * 0.06), Vec3::Y);
    }
    let (yaw, pitch, _) = tf.rotation.to_euler(EulerRot::YXZ);
    (fly.yaw, fly.pitch) = (yaw, pitch);
    let f = tf.forward();
    let fwd = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
    let right = fwd.cross(Vec3::Y);
    // the spot: `dist` along the line of sight, set on the ground (or the sea)
    let p = tf.translation + *f * dist;
    let spot = Vec3::new(p.x, gy(p.x, p.z), p.z);
    let wet = host.is_water(spot.x as f64, spot.z as f64);
    effects.fixed_dt = args.shot.is_some().then_some(STEP);
    // a firing `age` seconds before the picture (the picture is taken after the warm-up and the measured frames)
    let period = kind.period();
    let next = if args.shot.is_some() {
        let t_shot = (crate::WARMUP + 1 + args.frames) as f64 * STEP;
        let mut t = t_shot - age;
        while t - period > 0.2 {
            t -= period;
        }
        t.max(0.2)
    } else {
        0.5
    };
    effects.note = format!(
        "fxtest: {name}, the spot at x {:.1} y {:.2} z {:.1} ({}), {dist} m from the camera at x {:.1} y {:.1} z {:.1}\n",
        spot.x,
        spot.y,
        spot.z,
        if wet { "sea" } else { "land" },
        tf.translation.x,
        tf.translation.y,
        tf.translation.z
    );
    commands.insert_resource(FxTest {
        kind,
        spot,
        fwd,
        right,
        cam0: tf.translation,
        dist,
        dolly: args.autofly,
        clock: 0.0,
        next,
        burst: (0, 0.0),
        rounds: Vec::new(),
        trail_t: 0.0,
        fired: 0,
        last: -1.0,
        start: true,
    });
}

/// Where the camera stands when `--cam` is not given: eye high on HOME ISLAND by the pad, looking along the most even
/// ground of sixteen headings; for the sea, at the nearest shore looking out.
fn place(host: &FxHost, sea: bool, dist: f32) -> (Vec3, Vec3) {
    let pad = host.0.0.lock().map(|z| (z.pads[0].x as f32, z.pads[0].z as f32)).unwrap_or((0.0, 0.0));
    let base = Vec3::new(pad.0, 0.0, pad.1);
    let h = |p: Vec3| host.0.0.lock().map(|mut z| z.exact(p.x as f64, p.z as f64) as f32).unwrap_or(0.0);
    let dirs: Vec<Vec3> =
        (0..16).map(|k| Vec3::new((k as f32 * 0.3927).cos(), 0.0, (k as f32 * 0.3927).sin())).collect();
    if sea {
        // the first heading that meets 80 m of open water, nearest first
        let mut best: Option<(f32, Vec3)> = None;
        for &d in &dirs {
            let mut s = 20.0;
            while s < 4000.0 {
                let p = base + d * s;
                if h(p) <= 0.0 && (1..=8).all(|k| h(p + d * (k as f32 * 10.0)) <= 0.0) {
                    if best.is_none_or(|(b, _)| s < b) {
                        best = Some((s, d));
                    }
                    break;
                }
                s += 5.0;
            }
        }
        if let Some((s, d)) = best {
            let at = base + d * (s - 12.0).max(0.0);
            return (Vec3::new(at.x, h(at).max(0.0) + 2.5, at.z), d);
        }
    }
    // the heading whose ground out to past the spot rises and falls least
    let mut best = (f32::MAX, dirs[0]);
    for &d in &dirs {
        let hs: Vec<f32> = (0..=12).map(|k| h(base + d * (k as f32 * (dist + 20.0) / 12.0))).collect();
        if hs.iter().any(|&v| v <= 0.5) {
            continue;
        }
        let lo = hs.iter().copied().fold(f32::MAX, f32::min);
        let hi = hs.iter().copied().fold(f32::MIN, f32::max);
        if hi - lo < best.0 {
            best = (hi - lo, d);
        }
    }
    let d = best.1;
    // a few metres back from the pad's middle, eye high
    let at = base - d * 8.0;
    (Vec3::new(at.x, h(at).max(0.0) + 1.8, at.z), d)
}

impl FxTest {
    fn at(&self, side: f32, ahead: f32, host: &FxHost) -> Vec3 {
        let p = self.spot + self.right * side + self.fwd * ahead;
        Vec3::new(p.x, host.ground_y(p.x as f64, p.z as f64) as f32, p.z)
    }
}

fn explode(fx: &mut Fx, d: &mut dyn Dice, host: &dyn Host, p: Vec3, kind: &str) {
    fx.hit(d, host, kind, p.x as f64, p.y as f64, p.z as f64, &ExplodeOpts::default());
}

/// The firings of one kind at one spot. `phase` is the time since this kind's loop began its period.
fn fire_kind(t: &mut FxTest, kind: Kind, base: Vec3, fx: &mut Fx, d: &mut dyn Dice, host: &FxHost, start: bool) {
    let (x, z) = (base.x as f64, base.z as f64);
    let gun_dir = (t.right + Vec3::Y * 0.02).normalize();
    match kind {
        Kind::Explode | Kind::Battle => explode(fx, d, host, base, "shell105"),
        Kind::Bomb => explode(fx, d, host, base, "mk82"),
        Kind::Wreck => explode(fx, d, host, base, "wreck"),
        Kind::Impact | Kind::Water => t.burst = (8, 0.0),
        Kind::Muzzle => t.burst = (12, 0.0),
        Kind::Tracer => t.burst = (30, 0.0),
        Kind::Cannon => {
            let m = base + Vec3::Y * 2.2;
            fx.muzzle(d, m.x as f64, m.y as f64, m.z as f64, gun_dir.x as f64, gun_dir.y as f64, gun_dir.z as f64, 2.5);
            t.rounds.push(Round { p: m, v: gun_dir * 700.0, life: 1.0, col: None, own: false, trail: false });
        }
        Kind::Trail => {
            // a missile from the left, climbing across the view at 90 m/s
            let p = base - t.right * 70.0 + Vec3::Y * 3.0;
            let v = (t.right + Vec3::Y * 0.12).normalize() * 90.0;
            t.rounds.push(Round { p, v, life: 2.2, col: Some([1.0, 0.85, 0.6]), own: false, trail: true });
        }
        Kind::Flak => {
            let (ox, oy, oz) = (dice_v(d, 10.0), 22.0 + dice_v(d, 6.0), dice_v(d, 6.0));
            let p = base + t.right * ox + t.fwd * oz;
            fx.flak(d, p.x as f64, (base.y + oy) as f64, p.z as f64);
        }
        Kind::All | Kind::None => {}
    }
    if start && kind == Kind::Battle {
        let w = t.at(-10.0, 6.0, host);
        explode(fx, d, host, w, "wreck");
    }
    if kind == Kind::Water {
        // a shell bursting in the sea
        fx.explode(d, host, x, 0.0, z, 1.5, &ExplodeOpts { debris: Some(2.0), ..ExplodeOpts::default() });
    }
}

/// One round of a burst.
fn burst_round(t: &mut FxTest, kind: Kind, base: Vec3, fx: &mut Fx, d: &mut dyn Dice, host: &FxHost) {
    match kind {
        Kind::Impact | Kind::Water => {
            let p = base + t.right * dice_v(d, 2.5) + t.fwd * dice_v(d, 2.5);
            let (x, z) = (p.x as f64, p.z as f64);
            if kind == Kind::Water {
                fx.impact(d, host, x, 0.0, z, Impact::Water);
            } else {
                fx.impact(d, host, x, host.ground_y(x, z), z, Impact::Ground);
            }
        }
        Kind::Muzzle | Kind::Tracer => {
            // the gun (an M60 on its bipod, firing across the view; a tracer stream from far to the left)
            let (m, dir, s) = if kind == Kind::Muzzle {
                (base + Vec3::Y * 0.5, (t.right + Vec3::Y * 0.01).normalize(), 0.5)
            } else {
                // (4 m and 8 % of the distance above the spot: seen over whatever lies between)
                let h = 4.0 + 0.08 * t.dist;
                (base - t.right * 160.0 + Vec3::Y * h - t.fwd * 10.0, (t.right + Vec3::Y * 0.02).normalize(), 0.0)
            };
            if s > 0.0 {
                let (dx, dy, dz) = (dir.x as f64, dir.y as f64, dir.z as f64);
                fx.muzzle(d, m.x as f64, m.y as f64, m.z as f64, dx, dy, dz, s);
                // the brass, thrown to the gun's right
                let up = Vec3::Y;
                let side = dir.cross(up);
                let v = side * 3.0 + up * 2.5;
                fx.casing(d, m.x as f64, m.y as f64, m.z as f64, v.x as f64, v.y as f64, v.z as f64);
            }
            let spread = Vec3::new(dice_v(d, 0.004), dice_v(d, 0.004), dice_v(d, 0.004));
            let own = t.fired.is_multiple_of(2);
            t.rounds.push(Round { p: m, v: (dir + spread) * 850.0, life: 1.4, col: None, own, trail: false });
        }
        _ => {}
    }
}

/// Each frame, before fxdraw.rs's `step`: the camera (with `--autofly`), the loop's firings, the rounds in flight.
pub fn fire(
    time: Res<Time>,
    ground: Res<Ground>,
    mut test: ResMut<FxTest>,
    mut effects: ResMut<Effects>,
    mut cam: Single<&mut Transform, crate::MainCam>,
) {
    let dt = effects.fixed_dt.unwrap_or_else(|| time.delta_secs_f64().min(0.1));
    let t = &mut *test;
    t.clock += dt;
    if t.dolly {
        // through the spot and 40 m past it, 4 m higher than the eye, at 6 m/s; then from the start again
        let run = t.dist + 40.0;
        let s = (t.clock as f32 * 6.0) % run;
        cam.translation = t.cam0 + Vec3::Y * 4.0 + t.fwd * s;
    }
    let host = FxHost(&ground);
    let kind = t.kind;
    effects.spawn(&ground, |fx, d, _| {
        let spots: Vec<(Kind, Vec3)> = if kind == Kind::All {
            vec![
                (Kind::Explode, t.spot),
                (Kind::Wreck, t.at(-14.0, 8.0, &host)),
                (Kind::Impact, t.at(10.0, -6.0, &host)),
                (Kind::Muzzle, t.at(16.0, 4.0, &host)),
                (Kind::Flak, t.spot),
                (Kind::Trail, t.at(0.0, 20.0, &host)),
            ]
        } else {
            vec![(kind, t.spot)]
        };
        let start = t.start;
        t.start = false;
        if start && kind == Kind::All {
            // the wreck burns from the start; the rest keep their own loops below
            fire_kind(t, Kind::Wreck, spots[1].1, fx, d, &host, true);
        }
        if t.clock >= t.next {
            t.next += kind.period();
            t.fired += 1;
            t.last = t.clock;
            for &(k, p) in &spots {
                if kind == Kind::All && k == Kind::Wreck {
                    continue;
                }
                fire_kind(t, k, p, fx, d, &host, start || t.fired == 1);
            }
        }
        // a burst's rounds, 12 a second (the loop of `all` fires its guns each second)
        if t.burst.0 > 0 {
            t.burst.1 -= dt;
            while t.burst.0 > 0 && t.burst.1 <= 0.0 {
                t.burst.1 += 0.08;
                t.burst.0 -= 1;
                for &(k, p) in &spots {
                    burst_round(t, k, p, fx, d, &host);
                }
            }
        }
        // the rounds in flight: a streak a frame (war.js `tracer`), an impact where one meets the ground
        let dtf = dt as f32;
        let trail_left = &mut t.trail_t;
        t.rounds.retain_mut(|r| {
            let prev = r.p;
            if !r.trail {
                r.v.y -= 9.81 * dtf;
            }
            r.p += r.v * dtf;
            r.life -= dt;
            let (x, y, z) = (r.p.x as f64, r.p.y as f64, r.p.z as f64);
            fx.tracer(d, r.col, r.own, x, y, z, prev.x as f64, prev.y as f64, prev.z as f64);
            if r.trail {
                // a puff every 0.4 m of the path (a puff is born 0.6 m across), so the trail is one line (war.js
                // puffs every 50 ms: 4 to 30 m apart at a missile's speed, a dotted line)
                let seg = (r.p - prev).length() as f64;
                let mut s = *trail_left;
                while s < seg {
                    let q = prev.lerp(r.p, (s / seg) as f32);
                    fx.trail(d, q.x as f64, q.y as f64, q.z as f64, 0.8);
                    s += 0.4;
                }
                *trail_left = s - seg;
            }
            let gy = host.ground_y(x, z);
            if y <= gy {
                let k = if host.is_water(x, z) { Impact::Water } else { Impact::Ground };
                fx.impact(d, &host, x, gy, z, k);
                return false;
            }
            r.life > 0.0
        });
    });
    effects.note = effects.note.lines().next().map(|l| format!("{l}\n")).unwrap_or_default()
        + &format!(
            "fxtest: fired {} times, the last {:.2} s before this frame; {} rounds in flight\n",
            t.fired,
            if t.last < 0.0 { f64::NAN } else { t.clock - t.last },
            t.rounds.len()
        );
}

/// The test menu's page "effects" (testui.rs): each kind of `--fxtest` fired 30 m ahead of the camera as it stands
/// (whatever view the player is in), on its loop until another is chosen; "stop" ends it. The menu closes on a choice,
/// so the effects run (they stand still while the game is paused).
pub fn menu(app: &mut App) {
    macro_rules! kind {
        ($label:expr, $k:expr) => {
            crate::testui::entry(app, "effects", $label, |w| start(w, $k))
        };
    }
    kind!("a 105 mm shell (every 7 s)", Kind::Explode);
    kind!("a Mk 82 bomb (every 12 s, a fire left)", Kind::Bomb);
    kind!("a burning wreck", Kind::Wreck);
    kind!("rounds into the ground", Kind::Impact);
    kind!("rounds and a shell into the sea", Kind::Water);
    kind!("a machine gun firing across the view", Kind::Muzzle);
    kind!("a 105 mm gun firing", Kind::Cannon);
    kind!("a missile crossing, its trail", Kind::Trail);
    kind!("flak overhead", Kind::Flak);
    kind!("a burst of tracer", Kind::Tracer);
    kind!("a shell beside a burning wreck", Kind::Battle);
    kind!("every land kind at once", Kind::All);
    kind!("stop", Kind::None);
}

/// A menu choice: the test's state for `kind` at the spot 30 m along the camera's line of sight (on the ground or the
/// sea), the camera left where it is.
fn start(world: &mut World, kind: Kind) {
    crate::testui::close(world);
    // (no effects at --look below 10: nothing to fire into)
    if kind == Kind::None || !world.contains_resource::<Effects>() {
        world.remove_resource::<FxTest>();
        return;
    }
    let mut q = world.query_filtered::<&Transform, crate::MainCam>();
    let Some(tf) = q.iter(world).next().copied() else { return };
    let dist = 30.0;
    let spot = world.resource_scope::<Ground, _>(|_, ground| {
        let host = FxHost(&ground);
        let p = tf.translation + *tf.forward() * dist;
        Vec3::new(p.x, host.ground_y(p.x as f64, p.z as f64) as f32, p.z)
    });
    let f = tf.forward();
    let fwd = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z);
    if let Some(mut e) = world.get_resource_mut::<Effects>() {
        e.note = format!("fxtest: {kind:?} from the test menu at x {:.1} y {:.2} z {:.1}\n", spot.x, spot.y, spot.z);
    }
    world.insert_resource(FxTest {
        kind,
        spot,
        fwd,
        right: fwd.cross(Vec3::Y),
        cam0: tf.translation,
        dist,
        dolly: false,
        clock: 0.0,
        next: 0.3,
        burst: (0, 0.0),
        rounds: Vec::new(),
        trail_t: 0.0,
        fired: 0,
        last: -1.0,
        start: true,
    });
}
