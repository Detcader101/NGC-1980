//! The skeleton's pose from the controller's state (SOLDIER.md "The body"; briefs soldier2 goal 2, soldier4).
//! Engine-free.
//!
//! One call a tick: [`Poser::step`] (or [`Poser::step_dt`] at a lower rate, for a crowd) takes the controller's
//! [`View`] (and the world, for the ground under each foot) and leaves the 63 joints' local rotations, the
//! model-space and world-space joint frames, the rifle's frame and the eye. [`Poser::skin_matrices`] gives the
//! skinning matrices for 63, 24 or 16 joints ([`Tier`]). A tick allocates nothing (soldier4).
//!
//! **What it does, in order, each tick:**
//! 1. *Stances as a chain of keys on the eye's height* (soldier4): standing (1.62 m), kneeling (1.12 m), on both
//!    knees bent forward (`kneel_low`, at its own eye height), prone (0.36 m). The controller's eye height (`View::eye_h`,
//!    continuous through a change and its reversal) picks the two keys it lies between and the share of each, so a
//!    stance change is a motion through the keys in exactly the controller's time, reversible anywhere.
//! 2. *Locomotion*: standing, the gait clips of four directions (forward `walk` / `run` / `sprint`, `back_walk` /
//!    `back_run`, `side_walk_l|r` / `side_run_l|r`: each from its own capture, soldier4) blended by the travel's
//!    direction and by speed, on one phase advanced by the cadence; crouched, `crouch_walk` with the legs turned
//!    toward the travel and played backwards for a backward travel; still, the key's own legs (a fighting stance, the
//!    kneel, prone). Each foot's stride is scaled to the speed and turned onto the travel ("stride warping").
//! 3. *The torso* from the rifleman's tables (`stand_ready` / `stand_aim` / `sprint_low` / `kneel_ready` /
//!    `kneel_aim` / `kneel_low` / `prone_aim`), blended by the sights' progress, the weapon's carriage and the stance;
//!    the spine held in the model frame over the gait's own (the chest steady for the rifle, the hips free); then the
//!    additive layers: the aim's pitch and its offset in yaw through the spine, the lean (the hips shifted, the spine
//!    rolled, the neck rolled back so that the head tilts as the camera does), the body's lean into a start and
//!    against a stop, the breath in the chest.
//! 4. *Inertialization* (Bollo, GDC 2018; Holden's critically damped offsets): when the target pose jumps, the
//!    difference from the last drawn pose is kept as an offset that decays (half-life 0.08 s): no pop.
//! 5. *Feet*: each foot planted while its clip marks it on the ground (the ball locked where it was set down, on the
//!    ground [`SoldierWorld::floor`] answers there, the sole turned to the ground's slope), released into its swing
//!    with the difference decaying, re-stepped one foot at a time if the body turns away from it; through a stance
//!    change the feet follow the keys (no lock); two-bone inverse kinematics for each leg, the pelvis lowered where a
//!    leg cannot reach (slopes, steps).
//! 6. *The rifle* (M16A1 anchors from `ngc-infantry`'s measured model): aimed, on the sight line through the right
//!    eye along the aim ray, canted with the lean; else held where the table puts it relative to the chest.
//! 7. *Hands*: two-bone inverse kinematics for each arm onto the pistol grip and under the handguard, the elbows
//!    toward the table's directions (the support elbow under the rifle); the fingers from the tables; the twist bones
//!    taking half the roll.
//! 8. A last guard on each joint's turn rate (legs 30 rad/s, the rest 9: a pop the layers above missed).

use crate::data::{self, TICK};
use crate::skelfile::{Clip, Clips, Skel};
use crate::soldier::View;
use crate::world::SoldierWorld;
use ngc_core::jsmath as m;
use ngc_core::three::{Quaternion as Q, Vector3 as V};
use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

const UP: V = V::new(0.0, 1.0, 0.0);
const FWD: V = V::new(0.0, 0.0, -1.0);
const RIGHT: V = V::new(1.0, 0.0, 0.0);

/// The support hand's palm from the rifle's `fore` anchor: under the handguard (its radius about 30 mm), 110 mm to the
/// rear of the anchor, by the delta ring (`poses.py` SUPPORT: keep the two in step).
pub const SUPPORT: V = V::new(0.0, -0.03, 0.11);
/// The most the pelvis comes down for the legs to reach (m): a slope's lower foot, a step (soldier4: 0.30; the first
/// pass's 0.10 was for flat ground only).
pub const MAX_DROP: f64 = 0.30;
/// The drawn pose's per-joint turn caps (rad/s): legs, and everything else (the last guard).
pub const LEG_RATE_CAP: f64 = 30.0;
pub const RATE_CAP: f64 = 9.0;
/// The inertialization's half-life (s).
pub const INERTIA_HALF_LIFE: f64 = 0.08;
/// A target joint whose turn changes by more than this (rad/s) in one tick has jumped: inertialize.
pub const JUMP_RATE: f64 = 6.0;
/// Crouched, the legs turn at most this far toward a sideways travel (rad).
pub const LEG_YAW_MAX: f64 = 60.0 * PI / 180.0;
/// A planted foot further than this (m) from where its leg would put it is re-stepped (one foot at a time).
pub const RESTEP: f64 = 0.12;
/// A re-step's duration (s) and its foot's lift (m).
pub const RESTEP_T: f64 = 0.24;
pub const RESTEP_LIFT: f64 = 0.06;
/// A released foot's offset half-life (s).
pub const RELEASE_HALF_LIFE: f64 = 0.05;
/// The lean: the share of the head's sideways offset the hips take (the feet planted), the rest the spine's roll.
pub const LEAN_HIPS: f64 = 0.3;
/// The body's lean into a start and against a stop: rad per g of the body's acceleration, its most (rad), and the
/// spring's angular frequency (rad/s): a start's 25 m/s² peak leans him about 4 degrees for a quarter second.
pub const ACCEL_LEAN: [f64; 3] = [0.35, 0.14, 11.0];
/// The most a planted foot turns to the ground's slope (rad).
pub const FOOT_SLOPE_MAX: f64 = 30.0 * PI / 180.0;

/// The hands' frames in the rifle's: (the hand's long axis, the palm's normal), left and right.
const HAND_AXES: [(V, V); 2] =
    [(V::new(0.45, 0.35, -0.82), V::new(0.35, 0.93, 0.1)), (V::new(-0.42, 0.45, -0.78), V::new(-0.9, -0.15, -0.35))];
/// What the fingers close round, in the rifle's frame (soldier4): a point on the axis, its direction, the radius (m).
/// The M16A1's round handguard (about 58 mm across, on the bore 66 mm under the sight line) and its pistol grip
/// (about 30 mm across at the fingers, raked back 25 degrees; its axis through the grip anchor, measured from
/// `ngc-infantry`'s weaponmodels/m16.rs anchors).
const HANDGUARD: (V, V, f64) = (V::new(0.0, -0.066, 0.0), V::new(0.0, 0.0, 1.0), 0.029);
const GRIP: (V, V, f64) = (V::new(0.0, -0.168, 0.042), V::new(0.0, -0.906, 0.423), 0.016);

/// The finger curls that close a hand round a cylinder (soldier4: the first pass's fixed table left the support
/// hand's fingers flat along the handguard and the right thumb off the grip). The hand sits where the arms' IK puts
/// it on the rifle (`HAND_AXES`, the palm on its point); each finger's three bones curl together (in the proportions
/// 1 : 1.15 : 0.8 of a closing finger) until its joints and tip lie on the cylinder's surface (the finger's own
/// thickness, 9 mm, outside it); the thumb also turns across the palm. Returns the fingers' locals by `fingers` index.
fn fit_fingers(s: &Skel, j: &Joints, palm_pt: [V; 2], palm_n: [V; 2], base: &[Q; 30]) -> [Q; 30] {
    let mut out = *base;
    let m16 = &s.m16;
    for sd in 0..2 {
        let (ax, pn) = HAND_AXES[sd];
        let hand_w = frame_to_frame(UP, palm_n[sd], ax, pn);
        let palm = if sd == 0 { m16.fore + SUPPORT } else { m16.grip + V::new(0.014, 0.0, 0.0) };
        let wrist = palm - rot(hand_w, palm_pt[sd]);
        let (c0, cd, r) = if sd == 0 { HANDGUARD } else { GRIP };
        let dist = |p: V| {
            let d = p - c0;
            (d - cd * d.dot(cd)).length()
        };
        let sfx = if sd == 0 { "_l" } else { "_r" };
        for f in ["index", "middle", "ring", "pinky", "thumb"] {
            // the right index lies along the receiver, outside the guard (the table's): not closed
            if sd == 1 && f == "index" {
                continue;
            }
            let ks: Vec<usize> = if f == "thumb" {
                (1..=3).map(|i| s.i(&format!("thumb_0{i}{sfx}"))).collect()
            } else {
                (1..=3).map(|i| s.i(&format!("{f}_0{i}{sfx}"))).collect()
            };
            let idx: Vec<usize> =
                ks.iter().map(|k| j.fingers[..j.n_fingers].iter().position(|x| x == k).expect("finger")).collect();
            let pose = |curl: f64, spread: f64| -> ([Q; 3], f64) {
                let pat = [1.0, 1.15, 0.8];
                let mut l = [Q::IDENTITY; 3];
                for i in 0..3 {
                    l[i] = mul(s.rest_r[ks[i]], q_axis(RIGHT, curl * pat[i]));
                }
                if f == "thumb" {
                    l[0] = mul(mul(s.rest_r[ks[0]], q_axis(V::new(0.0, 0.0, 1.0), spread)), q_axis(RIGHT, curl * 0.4));
                }
                // FK from the hand (the finger's first bone's parent is the hand)
                let mut wq = hand_w;
                let mut wp = wrist;
                let mut err = 0.0;
                for i in 0..3 {
                    wp = wp + rot(wq, s.rest_t[ks[i]]);
                    wq = mul(wq, l[i]);
                    let pts = if i == 2 { [wp, wp + rot(wq, V::new(0.0, 0.022, 0.0))] } else { [wp, wp] };
                    for p in pts {
                        let d = dist(p) - (r + 0.009);
                        // inside the rifle is far worse than a little off it
                        err += if d < 0.0 { 25.0 * d * d } else { d * d } * if i == 0 { 0.3 } else { 1.0 };
                    }
                }
                (l, err)
            };
            let mut best = (f64::INFINITY, 0.0, 0.0);
            let spreads: &[f64] = if f == "thumb" { &[-0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9] } else { &[0.0] };
            for &sp in spreads {
                for k in 0..=180 {
                    let curl = k as f64 * 0.01;
                    let (_, e) = pose(curl, sp);
                    if e < best.0 {
                        best = (e, curl, sp);
                    }
                }
            }
            let (l, _) = pose(best.1, best.2);
            for i in 0..3 {
                out[idx[i]] = l[i];
            }
        }
    }
    out
}

/// The skeleton and the clips, parsed once.
pub fn assets() -> &'static (Skel, Clips) {
    static A: OnceLock<(Skel, Clips)> = OnceLock::new();
    A.get_or_init(|| {
        let s = Skel::load();
        let c = Clips::load(s.len());
        (s, c)
    })
}

/// Which joints a skinning buffer carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    /// All 63 (the near level).
    Near,
    /// The middle level's 24.
    Mid,
    /// The far level's 16.
    Far,
}

// ---------------------------------------------------------------- small helpers
fn q_axis(axis: V, a: f64) -> Q {
    Q::from_axis_angle(axis, a)
}
fn mul(a: Q, b: Q) -> Q {
    a.multiply(b)
}
fn inv(q: Q) -> Q {
    q.conjugate()
}
fn rot(q: Q, v: V) -> V {
    v.apply_quaternion(q)
}
fn align(q: Q, r: Q) -> Q {
    if q.dot(r) < 0.0 { Q::new(-q.x, -q.y, -q.z, -q.w) } else { q }
}
/// Rotation vector (axis x angle) of a unit quaternion, the shorter way.
pub fn qlog(q: Q) -> V {
    let q = if q.w < 0.0 { Q::new(-q.x, -q.y, -q.z, -q.w) } else { q };
    let s = m::hypot3(q.x, q.y, q.z);
    if s < 1e-12 {
        return V::new(2.0 * q.x, 2.0 * q.y, 2.0 * q.z);
    }
    let a = 2.0 * m::atan2(s, q.w);
    V::new(q.x / s * a, q.y / s * a, q.z / s * a)
}
pub fn qexp(r: V) -> Q {
    let a = r.length();
    if a < 1e-12 {
        return Q::new(r.x * 0.5, r.y * 0.5, r.z * 0.5, 1.0).normalize();
    }
    let s = m::sin(a * 0.5) / a;
    Q::new(r.x * s, r.y * s, r.z * s, m::cos(a * 0.5))
}
fn nlerp_acc(acc: &mut [f64; 4], q: Q, w: f64, reference: Q) {
    let q = align(q, reference);
    acc[0] += q.x * w;
    acc[1] += q.y * w;
    acc[2] += q.z * w;
    acc[3] += q.w * w;
}
fn from_acc(a: [f64; 4]) -> Q {
    Q::new(a[0], a[1], a[2], a[3]).normalize()
}
fn slerp(a: Q, b: Q, t: f64) -> Q {
    if t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        a.slerp(b, t)
    }
}
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn wrap(a: f64) -> f64 {
    ((a + PI) % TAU + TAU) % TAU - PI
}
/// A critically damped follow of `x` toward `target` with angular frequency `om` (rad/s) over `dt`.
fn follow(x: &mut f64, v: &mut f64, target: f64, om: f64, dt: f64) {
    // exact for a constant target (the spring's closed form), stable at any dt
    let d = *x - target;
    let e = m::exp(-om * dt);
    let j = *v + d * om;
    *x = target + (d + j * dt) * e;
    *v = (*v - j * om * dt) * e;
}
/// The rotation taking the frame (y0, z0) onto (y1, z1) (each pair orthonormalised, y kept).
fn frame_to_frame(y0: V, z0: V, y1: V, z1: V) -> Q {
    let basis = |y: V, z: V| {
        let y = y.normalize();
        let x = y.cross(z).normalize();
        let z = x.cross(y);
        (x, y, z)
    };
    let (x0, y0, z0) = basis(y0, z0);
    let (x1, y1, z1) = basis(y1, z1);
    let r = |i: usize, j: usize| {
        let c1 = [x1, y1, z1];
        let c0 = [x0, y0, z0];
        c1[0].get_component(i) * c0[0].get_component(j)
            + c1[1].get_component(i) * c0[1].get_component(j)
            + c1[2].get_component(i) * c0[2].get_component(j)
    };
    let (m11, m12, m13, m21, m22, m23, m31, m32, m33) =
        (r(0, 0), r(0, 1), r(0, 2), r(1, 0), r(1, 1), r(1, 2), r(2, 0), r(2, 1), r(2, 2));
    let trace = m11 + m22 + m33;
    let q = if trace > 0.0 {
        let s = 0.5 / (trace + 1.0).sqrt();
        Q::new((m32 - m23) * s, (m13 - m31) * s, (m21 - m12) * s, 0.25 / s)
    } else if m11 > m22 && m11 > m33 {
        let s = 2.0 * (1.0 + m11 - m22 - m33).sqrt();
        Q::new(0.25 * s, (m12 + m21) / s, (m13 + m31) / s, (m32 - m23) / s)
    } else if m22 > m33 {
        let s = 2.0 * (1.0 + m22 - m11 - m33).sqrt();
        Q::new((m12 + m21) / s, 0.25 * s, (m23 + m32) / s, (m13 - m31) / s)
    } else {
        let s = 2.0 * (1.0 + m33 - m11 - m22).sqrt();
        Q::new((m13 + m31) / s, (m23 + m32) / s, 0.25 * s, (m21 - m12) / s)
    };
    q.normalize()
}
/// The twist (angle about the local +Y) of a local rotation relative to its rest.
fn twist_y(rest: Q, local: Q) -> f64 {
    let d = mul(inv(rest), local);
    let d = if d.w < 0.0 { Q::new(-d.x, -d.y, -d.z, -d.w) } else { d };
    2.0 * m::atan2(d.y, d.w)
}
/// A critically damped offset decaying toward zero (Holden's `decay_spring_damper_exact`).
fn decay(x: &mut V, v: &mut V, half_life: f64, dt: f64) {
    let y = 2.0 * std::f64::consts::LN_2 / half_life;
    let j1 = *v + *x * y;
    let e = m::exp(-y * dt);
    *x = (*x + j1 * dt) * e;
    *v = (*v - j1 * (y * dt)) * e;
}

/// The two-bone chain solved analytically: the root at `a` (bone lengths `l1`, `l2`), its end to `t`, the middle
/// joint bent toward `pole`. Returns the middle joint's position.
fn two_bone_mid(a: V, t: V, l1: f64, l2: f64, pole: V) -> V {
    let d = t - a;
    let dist = d.length().clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let u = if d.length() < 1e-9 { FWD } else { d.normalize() };
    let mut w = pole - u * pole.dot(u);
    if w.length() < 1e-6 {
        w = UP - u * UP.dot(u);
        if w.length() < 1e-6 {
            w = FWD - u * FWD.dot(u);
        }
    }
    let w = w.normalize();
    let ca = ((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist)).clamp(-1.0, 1.0);
    let sa = (1.0 - ca * ca).max(0.0).sqrt();
    a + (u * ca + w * sa) * l1
}

// ---------------------------------------------------------------- the joints by role
const N_MAX: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Joints {
    root: usize,
    pelvis: usize,
    spine: [usize; 3],
    neck: usize,
    head: usize,
    eye: usize,
    clav: [usize; 2],
    upper: [usize; 2],
    lower: [usize; 2],
    hand: [usize; 2],
    twist_up: [usize; 2],
    twist_lo: [usize; 2],
    thigh: [usize; 2],
    calf: [usize; 2],
    foot: [usize; 2],
    ball: [usize; 2],
    weapon_r: usize,
    fingers: [usize; 30],
    n_fingers: usize,
    /// pelvis, thighs, calves, feet, balls: what the gait clips own (the rate cap's leg set)
    leg: [bool; N_MAX],
    /// upper arms, forearms, hands, twists: the rifle's by IK (not capped)
    arm: [bool; N_MAX],
    /// the legs' joints as one contiguous run of the skin's order, and each arm's (for partial FK)
    legs_range: (usize, usize),
    arms_range: (usize, usize),
}

impl Joints {
    fn new(s: &Skel) -> Joints {
        assert!(s.len() <= N_MAX, "more joints than the pose's fixed arrays");
        let side = |n: &str| [s.i(&format!("{n}_l")), s.i(&format!("{n}_r"))];
        let mut fingers = [0usize; 30];
        let mut nf = 0;
        for (k, n) in s.names.iter().enumerate() {
            if ["thumb", "index", "middle", "ring", "pinky"].iter().any(|f| n.starts_with(f)) && nf < 30 {
                fingers[nf] = k;
                nf += 1;
            }
        }
        let mut j = Joints {
            root: s.i("Root"),
            pelvis: s.i("pelvis"),
            spine: [s.i("spine_01"), s.i("spine_02"), s.i("spine_03")],
            neck: s.i("neck_01"),
            head: s.i("head"),
            eye: s.i("eye"),
            clav: side("clavicle"),
            upper: side("upperarm"),
            lower: side("lowerarm"),
            hand: side("hand"),
            twist_up: side("upperarm_twist_01"),
            twist_lo: side("lowerarm_twist_01"),
            thigh: side("thigh"),
            calf: side("calf"),
            foot: side("foot"),
            ball: side("ball"),
            weapon_r: s.i("weapon_r"),
            fingers,
            n_fingers: nf,
            leg: [false; N_MAX],
            arm: [false; N_MAX],
            legs_range: (0, 0),
            arms_range: (0, 0),
        };
        j.leg[j.pelvis] = true;
        let mut lo = usize::MAX;
        let mut hi = 0;
        for sd in 0..2 {
            for k in [j.thigh[sd], j.calf[sd], j.foot[sd], j.ball[sd]] {
                j.leg[k] = true;
                lo = lo.min(k);
                hi = hi.max(k);
            }
        }
        j.legs_range = (lo, hi + 1);
        let (mut alo, mut ahi) = (usize::MAX, 0);
        for sd in 0..2 {
            for k in [j.upper[sd], j.lower[sd], j.hand[sd], j.twist_up[sd], j.twist_lo[sd]] {
                j.arm[k] = true;
                alo = alo.min(k);
                ahi = ahi.max(k);
            }
        }
        j.arms_range = (alo, ahi + 1);
        // the partial FK needs every joint in those runs to be a descendant of the limb (the skin's order puts each
        // limb's chain together: thighs to balls; upper arms to the right hand's twists, fingers and weapon_r)
        for k in lo..=hi {
            assert!(s.parent[k].is_some_and(|p| p == j.pelvis || j.leg[p]), "legs run");
        }
        j
    }
}

/// A torso table (from a pose clip): its spine in the model frame, the neck, head and clavicles' locals, the rifle.
#[derive(Clone, Copy, Debug)]
struct Torso {
    /// spine_01..03's model rotations (the root unturned)
    spine_w: [Q; 3],
    /// neck, head, clavicle_l, clavicle_r locals
    upper: [Q; 4],
    /// the rifle relative to spine_03, and whether it sits at the eye
    weapon: (Q, V, bool),
}

impl Torso {
    fn blend(a: &Torso, b: &Torso, t: f64) -> Torso {
        if t <= 0.0 {
            return *a;
        }
        if t >= 1.0 {
            return *b;
        }
        let s3 = |i: usize| slerp(a.spine_w[i], align(b.spine_w[i], a.spine_w[i]), t);
        let s4 = |i: usize| slerp(a.upper[i], align(b.upper[i], a.upper[i]), t);
        Torso {
            spine_w: [s3(0), s3(1), s3(2)],
            upper: [s4(0), s4(1), s4(2), s4(3)],
            weapon: (
                slerp(a.weapon.0, align(b.weapon.0, a.weapon.0), t),
                a.weapon.1.lerp(b.weapon.1, t),
                a.weapon.2 && b.weapon.2,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    locked: bool,
    /// the planted ball's world position
    at: V,
    /// a released foot's offset from its animated place, decaying
    off: V,
    off_v: V,
    /// where the ball was aimed last tick
    cur: V,
    /// a re-step under way: from, to, progress (s)
    step: Option<(V, V, f64)>,
    /// how far the sole is turned to the ground (0 swinging .. 1 planted), and its rate
    align: f64,
    align_v: f64,
}

/// The gait clips by direction: forward (walk, run, sprint), back (walk, run), left and right (walk, run).
#[derive(Clone, Copy, Debug)]
struct Gaits {
    fwd: [usize; 3],
    back: [usize; 2],
    left: [usize; 2],
    right: [usize; 2],
    crouch: usize,
}

/// The four directions' tiers: speeds (m/s) and cadences (steps a second) of their clips, and the travel's vector in
/// the model frame. (The cadences are the clips': motion.py's GAITS.)
const DIRS: [(V, [f64; 3], [f64; 3]); 4] = [
    (V::new(0.0, 0.0, -1.0), [1.52, 2.74, 5.5], [2.0, 3.0, 10.0 / 3.0]),
    (V::new(0.0, 0.0, 1.0), [0.912, 1.644, 99.0], [2.0, 3.0, 3.0]),
    (V::new(-1.0, 0.0, 0.0), [1.52, 2.192, 99.0], [3.0, 40.0 / 11.0, 40.0 / 11.0]),
    (V::new(1.0, 0.0, 0.0), [1.52, 2.192, 99.0], [3.0, 40.0 / 11.0, 40.0 / 11.0]),
];

/// The pose of one soldier, stepped with the controller.
#[derive(Clone, Debug)]
pub struct Poser {
    j: Joints,
    g: Gaits,
    clip_stand: usize,
    clip_kneel: usize,
    clip_kneel_low: usize,
    clip_prone: usize,
    t_stand_ready: Torso,
    t_stand_aim: Torso,
    t_sprint: Torso,
    t_kneel_ready: Torso,
    t_kneel_aim: Torso,
    t_kneel_low: Torso,
    t_prone: Torso,
    /// the fingers' locals (the same in every table)
    finger_local: [Q; 30],
    /// the stance keys' eye heights: standing, kneeling, on both knees, prone (m)
    key_eye: [f64; 4],
    /// the right palm: `weapon_r` in hand_r's frame; the left palm's point in hand_l's frame
    palm_pt: [V; 2],
    /// each hand's palm normal in its own frame
    palm_n: [V; 2],
    /// state
    phase: f64,
    cphase: f64,
    crouch_back: bool,
    leg_yaw: f64,
    leg_yaw_v: f64,
    dir_w: [f64; 4],
    dir_wv: [f64; 4],
    dir_cur: usize,
    /// the drawn eye's departure from the controller's (his forward, his right; m) at each stance key, kept while he is
    /// settled there: through a change the body is carried so that the departure moves from key to key with the
    /// controller's eye (the camera's path), not on its own
    key_dep: [[f64; 2]; 4],
    /// that carry (model frame) and its rate: set through a change, eased out when he has settled
    carry: [f64; 2],
    carry_v: [f64; 2],
    feet: [Foot; 2],
    /// the rifle's offset (rotation, its rate, position, its rate) and last place, relative to the chest
    w_off: (V, V, V, V),
    w_prev: (Q, V),
    /// the hands' targets away from the rifle (model frame: rotation, palm point, weight)
    hand_target: [Option<(Q, V, f64)>; 2],
    move_w: f64,
    move_wv: f64,
    gait_speed: f64,
    gait_speed_v: f64,
    pelvis_drop: f64,
    pelvis_drop_v: f64,
    /// the body's lean from its acceleration: forward and to his right (rad), their rates; last tick's velocity
    acc_lean: [f64; 2],
    acc_lean_v: [f64; 2],
    prev_vel: V,
    off_r: Vec<V>,
    off_v: Vec<V>,
    off_p: V,
    off_pv: V,
    prev_target: Vec<Q>,
    prev_target2: Vec<Q>,
    prev_target_p: V,
    prev_target_p2: V,
    prev_out_p: V,
    prev_out_p2: V,
    prev_out: Vec<Q>,
    prev_out2: Vec<Q>,
    started: bool,
    // scratch (allocated once)
    acc: Vec<[f64; 4]>,
    target: Vec<Q>,
    s_wr: Vec<Q>,
    s_wp: Vec<V>,
    /// outputs
    local: Vec<Q>,
    pelvis_t: V,
    model_r: Vec<Q>,
    model_p: Vec<V>,
    weapon_m: (Q, V),
    at: V,
    yaw: f64,
    contact: [f64; 2],
    /// the last tick's count of inertialization triggers (for tests)
    pub jumps: u32,
    /// how many joint-ticks the rate caps have held back since the start (for tests)
    pub capped: u64,
    /// the legs' need of a lower pelvis this tick and the drop drawn (m), for the measurements
    pub dbg: [f64; 2],
    prev_final: Vec<Q>,
}

impl Default for Poser {
    fn default() -> Self {
        Poser::new()
    }
}

impl Poser {
    pub fn new() -> Poser {
        let (s, c) = assets();
        let j = Joints::new(s);
        let ci = |n: &str| c.index(n).unwrap_or_else(|| panic!("no clip {n}"));
        let torso = |n: &str| -> Torso {
            let cl = c.get(n).unwrap_or_else(|| panic!("no clip {n}"));
            let (wr, _) = s.fk(cl.frame(0), cl.pelvis(0));
            let weapon = cl.weapon.unwrap_or((Q::IDENTITY, V::new(0.0, 0.0, -0.3), false));
            Torso {
                spine_w: [wr[j.spine[0]], wr[j.spine[1]], wr[j.spine[2]]],
                upper: [cl.rot(0, j.neck), cl.rot(0, j.head), cl.rot(0, j.clav[0]), cl.rot(0, j.clav[1])],
                weapon,
            }
        };
        let eye_of = |n: &str| -> f64 {
            let cl = c.get(n).unwrap_or_else(|| panic!("no clip {n}"));
            let (_, wp) = s.fk(cl.frame(0), cl.pelvis(0));
            wp[j.eye].y
        };
        let kl = eye_of("kneel_low").clamp(data::EYE[2] + 0.05, data::EYE[1] - 0.05);
        let mut finger_local = [Q::IDENTITY; 30];
        {
            let cl = c.get("stand_ready").expect("stand_ready");
            for (i, &k) in j.fingers[..j.n_fingers].iter().enumerate() {
                finger_local[i] = cl.rot(0, k);
            }
        }
        // the palms: the right is weapon_r (in the palm, the grip's frame: soldier-body1); the left the hand's point
        // two-thirds of the way to the middle finger's knuckle, 15 mm toward the palm. The palm's normal is where
        // the fingers curl to (a curled index tip's displacement), in the hand's frame.
        let mut palm_n = [V::new(0.0, 0.0, 1.0); 2];
        let mut palm_pt = [V::new(0.0, 0.08, 0.0); 2];
        for sd in 0..2 {
            let hand = j.hand[sd];
            let tip = s.i(if sd == 0 { "index_03_l" } else { "index_03_r" });
            let k1 = s.i(if sd == 0 { "index_01_l" } else { "index_01_r" });
            let tip_at = |curl: f64| {
                let mut l = s.rest_r.clone();
                l[k1] = mul(l[k1], q_axis(RIGHT, curl));
                let (wr, wp) = s.fk(&l, s.rest_t[j.pelvis]);
                wp[tip] + rot(wr[tip], V::new(0.0, 0.02, 0.0))
            };
            let d = tip_at(0.6) - tip_at(0.0);
            let hw = s.rest_world_r[hand];
            let y_w = rot(hw, UP);
            let n_w = (d - y_w * d.dot(y_w)).normalize();
            palm_n[sd] = rot(inv(hw), n_w);
            let mid = s.i(if sd == 0 { "middle_01_l" } else { "middle_01_r" });
            let p_w = s.rest_world_p[hand] + (s.rest_world_p[mid] - s.rest_world_p[hand]) * 0.66 + n_w * 0.015;
            palm_pt[sd] = rot(inv(hw), p_w - s.rest_world_p[hand]);
        }
        palm_pt[1] = rot(inv(s.rest_world_r[j.hand[1]]), s.rest_world_p[j.weapon_r] - s.rest_world_p[j.hand[1]]);
        let finger_local = fit_fingers(s, &j, palm_pt, palm_n, &finger_local);
        let n = s.len();
        let rest = s.rest_r.clone();
        Poser {
            g: Gaits {
                fwd: [ci("walk"), ci("run"), ci("sprint")],
                back: [ci("back_walk"), ci("back_run")],
                left: [ci("side_walk_l"), ci("side_run_l")],
                right: [ci("side_walk_r"), ci("side_run_r")],
                crouch: ci("crouch_walk"),
            },
            clip_stand: ci("stand"),
            clip_kneel: ci("kneel"),
            clip_kneel_low: ci("kneel_low"),
            clip_prone: ci("prone_aim"),
            t_stand_ready: torso("stand_ready"),
            t_stand_aim: torso("stand_aim"),
            t_sprint: torso("sprint_low"),
            t_kneel_ready: torso("kneel_ready"),
            t_kneel_aim: torso("kneel_aim"),
            // on both knees the rifle is held as kneeling at the ready, relative to the chest (the arms reach it)
            t_kneel_low: Torso { weapon: torso("kneel_ready").weapon, ..torso("kneel_low") },
            t_prone: torso("prone_aim"),
            finger_local,
            key_eye: [data::EYE[0], data::EYE[1], kl, data::EYE[2]],
            j,
            palm_pt,
            palm_n,
            phase: 0.0,
            cphase: 0.0,
            crouch_back: false,
            leg_yaw: 0.0,
            leg_yaw_v: 0.0,
            dir_w: [1.0, 0.0, 0.0, 0.0],
            dir_wv: [0.0; 4],
            dir_cur: 0,
            key_dep: [[0.19, 0.025], [0.25, 0.03], [0.3, 0.03], [0.11, 0.06]],
            carry: [0.0; 2],
            carry_v: [0.0; 2],
            feet: [Foot::default(); 2],
            w_off: (V::default(), V::default(), V::default(), V::default()),
            w_prev: (Q::IDENTITY, V::default()),
            hand_target: [None, None],
            move_w: 0.0,
            move_wv: 0.0,
            gait_speed: 0.0,
            gait_speed_v: 0.0,
            pelvis_drop: 0.0,
            pelvis_drop_v: 0.0,
            acc_lean: [0.0; 2],
            acc_lean_v: [0.0; 2],
            prev_vel: V::default(),
            off_r: vec![V::default(); n],
            off_v: vec![V::default(); n],
            off_p: V::default(),
            off_pv: V::default(),
            prev_target: rest.clone(),
            prev_target2: rest.clone(),
            prev_target_p: s.rest_t[1],
            prev_target_p2: s.rest_t[1],
            prev_out_p: s.rest_t[1],
            prev_out_p2: s.rest_t[1],
            prev_out: rest.clone(),
            prev_out2: rest.clone(),
            started: false,
            acc: vec![[0.0; 4]; n],
            target: rest.clone(),
            s_wr: s.rest_world_r.clone(),
            s_wp: s.rest_world_p.clone(),
            local: rest.clone(),
            pelvis_t: s.rest_t[1],
            model_r: s.rest_world_r.clone(),
            model_p: s.rest_world_p.clone(),
            weapon_m: (Q::IDENTITY, V::default()),
            at: V::default(),
            yaw: 0.0,
            contact: [1.0, 1.0],
            jumps: 0,
            capped: 0,
            dbg: [0.0; 2],
            prev_final: rest,
        }
    }

    fn skel(&self) -> &'static Skel {
        &assets().0
    }
    fn clips(&self) -> &'static Clips {
        &assets().1
    }

    /// The joints' local rotations (the skin's order) and the pelvis's local translation: what the program writes
    /// into its joint entities.
    pub fn local(&self) -> (&[Q], V) {
        (&self.local, self.pelvis_t)
    }
    /// A joint's local translation (its rest, but the pelvis's).
    pub fn local_t(&self, k: usize) -> V {
        if k == self.j.pelvis { self.pelvis_t } else { self.skel().rest_t[k] }
    }
    /// The joints in the model frame (feet at the origin, facing -Z).
    pub fn model(&self) -> (&[Q], &[V]) {
        (&self.model_r, &self.model_p)
    }
    /// The model frame's place in the world: the feet (the controller's `pos`) and the heading.
    pub fn placement(&self) -> (V, f64) {
        (self.at, self.yaw)
    }
    /// A joint in the world.
    pub fn world(&self, k: usize) -> (Q, V) {
        let r = q_axis(UP, self.yaw);
        (mul(r, self.model_r[k]), self.at + rot(r, self.model_p[k]))
    }
    /// The rifle's frame in the world (origin the rear sight's aperture on the sight line, -Z to the muzzle).
    pub fn weapon(&self) -> (Q, V) {
        let r = q_axis(UP, self.yaw);
        (mul(r, self.weapon_m.0), self.at + rot(r, self.weapon_m.1))
    }
    /// The rifle's anchor (in its frame) in the world.
    pub fn weapon_point(&self, p: V) -> V {
        let (q, o) = self.weapon();
        o + rot(q, p)
    }
    /// The eye (the eyeballs' midpoint: the camera of a later job) and the right eye (behind the sights), world.
    pub fn eyes(&self) -> (V, V) {
        let (q, p) = self.world(self.j.eye);
        (p, p + rot(q, V::new(self.skel().m16.right_eye_x, 0.0, 0.0)))
    }
    /// The palms' points (left, right) in the world: where the hands meet the rifle.
    pub fn palms(&self) -> [V; 2] {
        let f = |sd: usize| {
            let (q, p) = self.world(self.j.hand[sd]);
            p + rot(q, self.palm_pt[sd])
        };
        [f(0), f(1)]
    }
    /// Where the palms should be (the grip, under the handguard), world.
    pub fn grips(&self) -> [V; 2] {
        let s = self.skel();
        [self.weapon_point(s.m16.fore + SUPPORT), self.weapon_point(s.m16.grip + V::new(0.014, 0.0, 0.0))]
    }
    /// The balls of the feet in the world (left, right) and whether each is planted.
    pub fn balls(&self) -> ([V; 2], [bool; 2]) {
        ([self.world(self.j.ball[0]).1, self.world(self.j.ball[1]).1], [self.feet[0].locked, self.feet[1].locked])
    }
    /// The clips' contact weight of each foot this tick.
    pub fn contact(&self) -> [f64; 2] {
        self.contact
    }
    /// The stance keys' eye heights (standing, kneeling, on both knees, prone): the chain a stance change runs along.
    pub fn stance_keys(&self) -> [f64; 4] {
        self.key_eye
    }
    /// The joints a tier carries.
    pub fn tier_joints(tier: Tier) -> &'static [usize] {
        let s = &assets().0;
        static ALL: OnceLock<Vec<usize>> = OnceLock::new();
        match tier {
            Tier::Near => ALL.get_or_init(|| (0..s.len()).collect()),
            Tier::Mid => &s.mid,
            Tier::Far => &s.far,
        }
    }
    /// Skinning matrices (model joint matrix x inverse bind, column-major 4x4, f32) for a tier's joints, in the
    /// tier's order, in the model frame: `out` is cleared and filled.
    pub fn skin_matrices(&self, tier: Tier, out: &mut Vec<[f32; 16]>) {
        let s = self.skel();
        out.clear();
        for &k in Poser::tier_joints(tier) {
            // joint * inverse(rest): rotation R = r_k * inv(r0_k); translation p_k - R p0_k
            let r = mul(self.model_r[k], inv(s.rest_world_r[k]));
            let t = self.model_p[k] - rot(r, s.rest_world_p[k]);
            let (x, y, z, w) = (r.x, r.y, r.z, r.w);
            let c = [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y + z * w),
                2.0 * (x * z - y * w),
                0.0,
                2.0 * (x * y - z * w),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z + x * w),
                0.0,
                2.0 * (x * z + y * w),
                2.0 * (y * z - x * w),
                1.0 - 2.0 * (x * x + y * y),
                0.0,
                t.x,
                t.y,
                t.z,
                1.0,
            ];
            out.push(c.map(|v| v as f32));
        }
    }

    /// Sends a hand (0 left, 1 right) to a palm frame of the model (rotation of the hand, the palm's point), blended
    /// from its place on the rifle by `weight` (0..1); `None` gives it back to the rifle. For job 3's reloads and
    /// manipulations: the arm follows by IK, the twist bones with it.
    pub fn set_hand_target(&mut self, side: usize, target: Option<(Q, V)>, weight: f64) {
        self.hand_target[side.min(1)] = target.map(|(q, p)| (q, p, weight));
    }

    /// Start (or restart) at a view without blending from the previous pose.
    pub fn reset(&mut self) {
        self.started = false;
        self.feet = [Foot::default(); 2];
        for k in 0..self.off_r.len() {
            self.off_r[k] = V::default();
            self.off_v[k] = V::default();
        }
        self.off_p = V::default();
        self.off_pv = V::default();
    }

    /// One controller tick (1/360 s).
    pub fn step<W: SoldierWorld + ?Sized>(&mut self, v: &View, w: &mut W) {
        self.step_dt(v, w, TICK);
    }

    /// One step of `dt` seconds (soldier4; SOLDIER.md "The crowd": a soldier far away posed at 30 or 15 Hz from the
    /// view of that tick). Every spring and decay is exact for its step, so the pose at a lower rate is the same
    /// motion sampled less often (the rate caps scale with `dt`).
    pub fn step_dt<W: SoldierWorld + ?Sized>(&mut self, v: &View, w: &mut W, dt: f64) {
        let s = self.skel();
        let c = self.clips();
        let j = self.j;
        let n = s.len();
        self.yaw = v.yaw;
        self.at = V::new(v.pos[0], v.pos[1], v.pos[2]);
        let yaw_q = q_axis(UP, v.yaw);

        // ---- 1. the stance keys on the eye's height
        let ke = self.key_eye;
        let mut kw = [0.0f64; 4];
        let eh = v.eye_h;
        if eh >= ke[0] {
            kw[0] = 1.0;
        } else if eh <= ke[3] {
            kw[3] = 1.0;
        } else {
            for i in 0..3 {
                if eh <= ke[i] && eh >= ke[i + 1] {
                    let u = (ke[i] - eh) / (ke[i] - ke[i + 1]);
                    kw[i] = 1.0 - u;
                    kw[i + 1] = u;
                    break;
                }
            }
        }
        let [ws, wk, wl, wp] = kw;
        // the feet's lock: only at a still stance (standing or kneeling); through a change they follow the keys
        let near_key = (eh - ke[0]).abs().min((eh - ke[1]).abs());
        let lock_w = smooth(1.0 - near_key / 0.04) * (1.0 - wp);

        // ---- 2. locomotion
        let vel_w = V::new(v.vel[0], 0.0, v.vel[2]);
        let vel_l = rot(inv(yaw_q), vel_w);
        let speed = m::hypot2(vel_l.x, vel_l.z);
        if speed > 0.05 {
            // one direction's clips at a time (forward, back, left, right: the nearest, switched with 8 degrees of
            // hysteresis), cross-faded over about 0.3 s; between them the feet are turned onto the travel. A blend
            // of two directions' clips at once puts their feet out of step (soldier4: 36 mm slips on a diagonal).
            let (cs, sn) = (-vel_l.z / speed, -vel_l.x / speed);
            let raw = [cs, -cs, sn, -sn];
            let best = (0..4).fold(0, |b, d| if raw[d] > raw[b] { d } else { b });
            if raw[best] > raw[self.dir_cur] + 0.14 {
                self.dir_cur = best;
            }
        }
        {
            let mut tot = 0.0;
            for d in 0..4 {
                let tgt = if d == self.dir_cur { 1.0 } else { 0.0 };
                follow(&mut self.dir_w[d], &mut self.dir_wv[d], tgt, 14.0, dt);
                self.dir_w[d] = self.dir_w[d].clamp(0.0, 1.0);
                tot += self.dir_w[d];
            }
            for d in 0..4 {
                self.dir_w[d] /= tot.max(1e-9);
            }
        }
        let theta = if speed > 1e-6 { m::atan2(-vel_l.x, -vel_l.z) } else { 0.0 };
        // crouched: forward or backward (with hysteresis), the legs turned toward the travel
        if speed > 0.15 {
            let ct = m::cos(theta);
            if !self.crouch_back && ct < -0.35 {
                self.crouch_back = true;
            } else if self.crouch_back && ct > -0.2 {
                self.crouch_back = false;
            }
        }
        let crouch_share = if ws + wk > 1e-9 { wk / (ws + wk) } else { 0.0 };
        let leg_target = if speed < 0.12 {
            0.0
        } else if self.crouch_back {
            wrap(theta - PI).clamp(-LEG_YAW_MAX * 0.75, LEG_YAW_MAX * 0.75)
        } else {
            theta.clamp(-LEG_YAW_MAX, LEG_YAW_MAX)
        } * crouch_share;
        follow(&mut self.leg_yaw, &mut self.leg_yaw_v, leg_target, 14.0, dt);
        // still -> moving over about a quarter of a second; a start from still begins at the left foot's mid-stance
        let move_target = smooth(speed / 0.5);
        if self.move_w < 0.02 && move_target > 0.0 {
            self.phase = 0.25;
            self.cphase = 0.25;
        }
        // (from a knee the legs have further to go: up off the ground over about half a second)
        follow(&mut self.move_w, &mut self.move_wv, move_target, 16.0 - 9.0 * crouch_share, dt);
        self.move_w = self.move_w.clamp(0.0, 1.0);
        let still = 1.0 - self.move_w;
        follow(&mut self.gait_speed, &mut self.gait_speed_v, speed, 14.0, dt);
        self.gait_speed = self.gait_speed.max(0.0);
        let gsp = self.gait_speed;
        // the standing gaits: four directions, each its tiers by speed; the crouched gait
        let mut dir_tw = [[0.0f64; 3]; 4];
        let mut steps_stand = 0.0;
        for d in 0..4 {
            let (_, vv, ff) = DIRS[d];
            let (gw, st) = gait_weights(gsp, vv, ff);
            let mv = (1.0 - gw[0]).max(1e-9);
            for k in 0..3 {
                dir_tw[d][k] = gw[k + 1] / mv;
            }
            steps_stand += self.dir_w[d] * st;
        }
        let (_, csteps) = gait_weights(gsp.min(1.6), [1.4, 1.41, 1.42], [20.0 / 11.0; 3]);
        let cyc = |k: usize| {
            let cl = &c.clips[k];
            cl.speed * cl.duration()
        };
        let clip_of = |d: usize, k: usize| -> usize {
            match d {
                0 => self.g.fwd[k],
                1 => self.g.back[k.min(1)],
                2 => self.g.left[k.min(1)],
                _ => self.g.right[k.min(1)],
            }
        };
        // the cycle's travel as the blended clips make it (model frame, unturned), for the stride warp
        let mut dvec = V::default();
        for d in 0..4 {
            for k in 0..3 {
                let wgt = self.dir_w[d] * dir_tw[d][k];
                if wgt > 1e-9 {
                    dvec = dvec + DIRS[d].0 * (wgt * cyc(clip_of(d, k)));
                }
            }
        }
        let turn = q_axis(UP, self.leg_yaw * (1.0 - wp));
        let cdir = rot(turn, if self.crouch_back { V::new(0.0, 0.0, 1.0) } else { FWD });
        let d_cr = cdir * cyc(self.g.crouch);
        let stand_mv = ws * self.move_w;
        let crouch_mv = wk * self.move_w;
        let d_bl = dvec * stand_mv + d_cr * crouch_mv;
        let mv_tot = stand_mv + crouch_mv;
        let steps_bl = if mv_tot > 1e-9 { (steps_stand * stand_mv + csteps * crouch_mv) / mv_tot } else { 2.0 };
        let rate = steps_bl / 2.0;
        self.phase = (self.phase + rate * dt * self.move_w).rem_euclid(1.0);
        let csg = if self.crouch_back { -1.0 } else { 1.0 };
        self.cphase = (self.cphase + csg * rate * dt * self.move_w).rem_euclid(1.0);
        // the stride: the speed over the blended clips' own, turned from their travel onto the true travel
        let d_len = if mv_tot > 1e-9 { d_bl.length() / mv_tot } else { 0.0 };
        let stride =
            if d_len > 1e-6 && self.move_w > 1e-3 { (speed / (rate.max(1e-6) * d_len)).clamp(0.0, 1.6) } else { 1.0 };
        let d_hat = if d_bl.length() > 1e-9 { d_bl.normalize() } else { FWD };
        let travel_hat = if speed > 0.05 { V::new(vel_l.x, 0.0, vel_l.z).normalize() } else { d_hat };
        let warp_turn = m::atan2(d_hat.cross(travel_hat).y, d_hat.dot(travel_hat));

        // the lower body: every clip's locals blended
        for a in self.acc.iter_mut() {
            *a = [0.0; 4];
        }
        let mut accp = V::default();
        let mut con = [0.0f64; 2];
        {
            let acc = &mut self.acc;
            let mut add_clip = |cl: &Clip, ph: f64, wgt: f64| {
                if wgt <= 1e-6 {
                    return;
                }
                let (a, b, u) = cl.at_phase(ph);
                let (fa, fb) = (cl.frame(a), cl.frame(b));
                for k in 0..n {
                    let q = if a == b { fa[k] } else { slerp(fa[k], align(fb[k], fa[k]), u) };
                    nlerp_acc(&mut acc[k], q, wgt, s.rest_r[k]);
                }
                accp = accp + cl.pelvis(a).lerp(cl.pelvis(b), u) * wgt;
                let cbit = if u < 0.5 { cl.contact(a) } else { cl.contact(b) };
                con[0] += wgt * (cbit & 1) as f64;
                con[1] += wgt * ((cbit >> 1) & 1) as f64;
            };
            add_clip(&c.clips[self.clip_stand], 0.0, ws * still);
            for d in 0..4 {
                for k in 0..3 {
                    let wgt = ws * self.move_w * self.dir_w[d] * dir_tw[d][k];
                    add_clip(&c.clips[clip_of(d, k)], self.phase, wgt);
                }
            }
            add_clip(&c.clips[self.clip_kneel], 0.0, wk * still);
            add_clip(&c.clips[self.g.crouch], self.cphase, wk * self.move_w);
            add_clip(&c.clips[self.clip_kneel_low], 0.0, wl);
            add_clip(&c.clips[self.clip_prone], 0.0, wp);
        }
        for k in 0..n {
            self.target[k] = from_acc(self.acc[k]);
        }
        let mut pel_t = accp;
        self.contact = con;

        // the legs turned toward the travel (crouched): the pelvis (and with it everything) turned about the vertical
        // through the root; the torso is held in the model frame below, so only the legs and hips turn
        let rw_root = s.rest_world_r[j.root];
        {
            let pw = mul(rw_root, self.target[j.pelvis]);
            self.target[j.pelvis] = mul(inv(rw_root), mul(turn, pw));
            let p_model = s.rest_world_p[j.root] + rot(rw_root, pel_t);
            let p_model = rot(turn, p_model);
            pel_t = rot(inv(rw_root), p_model - s.rest_world_p[j.root]);
        }

        // ---- 3. the torso: tables, held in the model frame over the gait's spine
        let ads = smooth(v.ads);
        let port = smooth(1.0 - v.raise) * ws;
        let stand_t = Torso::blend(&Torso::blend(&self.t_stand_ready, &self.t_stand_aim, ads), &self.t_sprint, port);
        let kneel_t = Torso::blend(&self.t_kneel_ready, &self.t_kneel_aim, ads);
        let keys = [stand_t, kneel_t, self.t_kneel_low, self.t_prone];
        let tab = {
            let mut i = 0;
            while i < 3 && kw[i] < 1e-12 {
                i += 1;
            }
            if i < 3 { Torso::blend(&keys[i], &keys[i + 1], kw[i + 1]) } else { keys[3] }
        };
        // spine: held (mesh space) over the gait's: when moving 0.5 / 0.8 / 1.0, still the table's whole
        // (at a sprint the capture leans the trunk 25 degrees and would carry the head 20 cm ahead of the camera's
        // eye in a quarter second: the table holds it more upright)
        let sprint_w = self.dir_w[0] * dir_tw[0][2];
        let hold_mv = [0.5 + 0.4 * sprint_w, 0.8 + 0.15 * sprint_w, 1.0];
        s.fk_into(&self.target, pel_t, &mut self.s_wr, &mut self.s_wp);
        // the additive layers: aim pitch and yaw offset through the spine, the lean's roll, the breath, the body's
        // lean from its acceleration
        let rel_yaw = wrap(v.aim_yaw - v.yaw);
        let pitch = v.aim_pitch.clamp(-1.2, 1.2) * (1.0 - wp * 0.6);
        let lean_h = data::LEAN[0] * ws + data::LEAN[1] * (wk + wl) + data::LEAN[2] * wp;
        let lean_off = v.lean * lean_h;
        let hips_share = LEAN_HIPS * (1.0 - wp);
        let lever = 0.62 * (1.0 - wp) + 0.45 * wp;
        let lean_ang = m::asin(((1.0 - hips_share) * lean_off / lever).clamp(-0.9, 0.9));
        let roll_want =
            v.lean.abs() * (data::LEAN_ROLL[0] * ws + data::LEAN_ROLL[1] * (wk + wl) + data::LEAN_ROLL[2] * wp);
        let neck_back = -(lean_ang.abs() - roll_want).max(0.0) * lean_ang.signum();
        let breath = m::sin(v.breath_phase) * v.breath_depth * 0.012 * (1.0 - ads);
        {
            // the body's acceleration (model frame, his forward and his right) leaning him into a start, back
            // against a stop, out of a sideways change
            let a_w = (vel_w - self.prev_vel) * (1.0 / dt.max(1e-6));
            let a_l = rot(inv(yaw_q), a_w);
            let upright = (ws + wk) * (1.0 - ads * 0.7);
            let g = 9.81;
            let tf = (-ACCEL_LEAN[0] * (-a_l.z) / g).clamp(-ACCEL_LEAN[1], ACCEL_LEAN[1]) * upright;
            let ts = (ACCEL_LEAN[0] * 0.5 * a_l.x / g).clamp(-ACCEL_LEAN[1] * 0.5, ACCEL_LEAN[1] * 0.5) * upright;
            follow(&mut self.acc_lean[0], &mut self.acc_lean_v[0], tf, ACCEL_LEAN[2], dt);
            follow(&mut self.acc_lean[1], &mut self.acc_lean_v[1], ts, ACCEL_LEAN[2], dt);
            self.prev_vel = vel_w;
        }
        let acc_split = [0.6, 0.4, 0.0];
        let split = [0.3, 0.35, 0.35];
        let still_hold = 1.0 - self.move_w * (ws + wk);
        let mut cum = Q::IDENTITY;
        for (i, &k) in j.spine.iter().enumerate() {
            let p = s.parent[k].expect("spine has a parent");
            let gait = self.s_wr[k];
            let table = align(tab.spine_w[i], gait);
            let hold = 1.0 - (1.0 - hold_mv[i]) * (1.0 - still_hold);
            let held = slerp(gait, table, hold);
            // (the lean rolls about the line of fire, his model forward, whatever the blade of his shoulders)
            let fwd_axis = FWD;
            let a = mul(
                q_axis(UP, rel_yaw * split[i]),
                mul(
                    q_axis(
                        RIGHT,
                        pitch * split[i] + if i == 2 { breath } else { 0.0 } + self.acc_lean[0] * acc_split[i],
                    ),
                    q_axis(fwd_axis, lean_ang * split[i] - self.acc_lean[1] * acc_split[i]),
                ),
            );
            cum = mul(a, cum);
            let nw = mul(cum, held);
            self.target[k] = mul(inv(self.s_wr[p]), nw);
            self.s_wr[k] = nw;
        }
        {
            // the neck rolled back against the spine's roll (about the chest's forward axis, in the neck's parent's
            // frame) so that the head tilts as the camera does
            let pw = self.s_wr[j.spine[2]];
            let f_t = rot(mul(pw, inv(s.rest_world_r[j.spine[2]])), FWD);
            self.target[j.neck] = mul(q_axis(rot(inv(pw), f_t), neck_back), tab.upper[0]);
        }
        self.target[j.head] = tab.upper[1];
        self.target[j.clav[0]] = tab.upper[2];
        self.target[j.clav[1]] = tab.upper[3];
        for (i, &k) in j.fingers[..j.n_fingers].iter().enumerate() {
            self.target[k] = self.finger_local[i];
        }
        // the arms are set by the hands' IK below: their targets stay at rest (no clip's arm swing)
        for sd in 0..2 {
            for k in [j.upper[sd], j.lower[sd], j.hand[sd], j.twist_up[sd], j.twist_lo[sd]] {
                self.target[k] = s.rest_r[k];
            }
        }
        // the lean's hips: shifted toward the lean (the feet stay planted; the legs follow by IK)
        if hips_share > 0.0 {
            pel_t = pel_t + rot(inv(rw_root), RIGHT * (hips_share * lean_off));
        }

        // ---- 4. inertialization of the target
        self.jumps = 0;
        if !self.started {
            self.prev_target.copy_from_slice(&self.target);
            self.prev_target2.copy_from_slice(&self.target);
            self.prev_target_p = pel_t;
            self.prev_target_p2 = pel_t;
            self.prev_out_p2 = self.prev_out_p;
            self.prev_out_p = pel_t;
            self.prev_out.copy_from_slice(&self.target);
            self.prev_out2.copy_from_slice(&self.target);
        }
        let lim = JUMP_RATE * dt;
        let mut jumped = (pel_t - (self.prev_target_p * 2.0 - self.prev_target_p2)).length() > 1.0 * dt;
        if !jumped {
            for k in 0..n {
                // (a leg's own gait changes its turn by more than that at a sprint's frame boundaries: the legs' bar
                // is five times the rest's)
                let lim = if j.leg[k] { lim * 5.0 } else { lim };
                let pred = mul(mul(self.prev_target[k], inv(self.prev_target2[k])), self.prev_target[k]);
                if pred.angle_to(self.target[k]) > lim {
                    jumped = true;
                    break;
                }
            }
        }
        let jump_now = jumped && self.started;
        if jump_now {
            self.jumps = 1;
            for k in 0..n {
                let out = self.prev_out[k];
                let src_v = qlog(mul(out, inv(self.prev_out2[k]))) * (1.0 / dt);
                let dst_v = qlog(mul(self.prev_target[k], inv(self.prev_target2[k]))) * (1.0 / dt);
                self.off_r[k] = qlog(mul(out, inv(self.target[k])));
                self.off_v[k] = (src_v - dst_v).clamp_length(0.0, 20.0);
            }
            self.off_p = self.prev_out_p - pel_t;
            let src = (self.prev_out_p - self.prev_out_p2) * (1.0 / dt);
            let dst = (self.prev_target_p - self.prev_target_p2) * (1.0 / dt);
            self.off_pv = (src - dst).clamp_length(0.0, 3.0);
        }
        std::mem::swap(&mut self.prev_target2, &mut self.prev_target);
        self.prev_target.copy_from_slice(&self.target);
        self.prev_target_p2 = self.prev_target_p;
        self.prev_target_p = pel_t;
        for k in 0..n {
            decay(&mut self.off_r[k], &mut self.off_v[k], INERTIA_HALF_LIFE, dt);
            self.local[k] = if self.off_r[k].length_sq() > 1e-14 {
                mul(qexp(self.off_r[k]), self.target[k])
            } else {
                self.target[k]
            };
        }
        decay(&mut self.off_p, &mut self.off_pv, INERTIA_HALF_LIFE, dt);
        let mut pel_t = pel_t + self.off_p;
        std::mem::swap(&mut self.prev_out2, &mut self.prev_out);
        self.prev_out.copy_from_slice(&self.local);
        self.prev_out_p2 = self.prev_out_p;
        self.prev_out_p = pel_t;

        // ---- 5. feet: planted, swung, re-stepped; the soles to the ground's slope; legs by IK
        s.fk_into(&self.local, pel_t, &mut self.s_wr, &mut self.s_wp);
        {
            // the body carried with the controller's eye through a stance change (see `key_dep`)
            let eye_c = rot(inv(yaw_q), V::new(v.eye[0], v.eye[1], v.eye[2]) - self.at);
            let d = self.s_wp[j.eye] - eye_c;
            let dep = [-d.z, d.x];
            let settled = v.stance_progress >= 1.0 && v.stance == v.stance_to;
            if settled {
                let k = (0..4).fold(0, |b, i| if kw[i] > kw[b] { i } else { b });
                if kw[k] > 0.999 {
                    self.key_dep[k] = dep;
                }
                for a in 0..2 {
                    follow(&mut self.carry[a], &mut self.carry_v[a], 0.0, 15.0, dt);
                }
            } else {
                // kneel_low's departure: the kneel's and prone's, as far between them as its eye is
                let u = (ke[1] - ke[2]) / (ke[1] - ke[3]);
                let kd = [
                    self.key_dep[1][0] + (self.key_dep[3][0] - self.key_dep[1][0]) * u,
                    self.key_dep[1][1] + (self.key_dep[3][1] - self.key_dep[1][1]) * u,
                ];
                let mut want = [0.0; 2];
                for (i, &wi) in kw.iter().enumerate() {
                    let kdi = if i == 2 { kd } else { self.key_dep[i] };
                    want[0] += wi * kdi[0];
                    want[1] += wi * kdi[1];
                }
                let c = [want[0] - dep[0], want[1] - dep[1]];
                for a in 0..2 {
                    self.carry_v[a] = (c[a] - self.carry[a]) / dt.max(1e-9);
                    self.carry[a] = c[a];
                }
            }
            let shift = V::new(self.carry[1], 0.0, -self.carry[0]);
            if shift.length_sq() > 1e-12 {
                pel_t = pel_t + rot(inv(rw_root), shift);
                for p in self.s_wp.iter_mut().skip(1) {
                    *p = *p + shift;
                }
            }
        }
        let ball_rest_h = s.rest_world_p[j.ball[0]].y;
        let pelvis_m = self.s_wp[j.pelvis];
        let mut ankle_t = [V::default(); 2];
        let mut foot_t = [Q::IDENTITY; 2];
        let mut drop_need: f64 = 0.0;
        let moving = self.move_w;
        // rising off a knee into the crouched walk (or settling back onto it) is a change of posture too: the feet
        // follow the motion rather than stay locked where the kneel put them
        let fw = lock_w * (1.0 - crouch_share * (4.0 * moving * (1.0 - moving)).min(1.0));
        let other_stepping = [self.feet[1].step.is_some(), self.feet[0].step.is_some()];
        for sd in 0..2 {
            // the animated foot, its offset from the pelvis's ground point stretched along the clips' travel and
            // turned onto the true travel
            let (a_m, b_m) = (self.s_wp[j.foot[sd]], self.s_wp[j.ball[sd]]);
            let warp = |p: V| -> V {
                let base = V::new(pelvis_m.x, 0.0, pelvis_m.z);
                let d = p - base;
                let h = V::new(d.x, 0.0, d.z);
                let along = h.dot(d_hat);
                let perp = h - d_hat * along;
                let stretched = d_hat * (along * (1.0 + (stride - 1.0) * moving)) + perp;
                let turned = rot(q_axis(UP, warp_turn * moving), stretched);
                base + V::new(turned.x, d.y, turned.z)
            };
            let b_w = self.at + rot(yaw_q, warp(b_m));
            let a_rel_anim = rot(yaw_q, a_m - b_m);
            let foot_anim_w = mul(yaw_q, self.s_wr[j.foot[sd]]);
            // the ground under the ball and its slope (four probes 10 cm apart)
            let ground = |w: &mut W, x: f64, z: f64, y: f64| -> f64 {
                let g = w.floor(x, z, y + 0.5, 1.0);
                if g.is_finite() { g } else { y }
            };
            let g_here = ground(w, b_w.x, b_w.z, self.at.y);
            let nrm = {
                let e = 0.1;
                let gx0 = ground(w, b_w.x - e, b_w.z, g_here);
                let gx1 = ground(w, b_w.x + e, b_w.z, g_here);
                let gz0 = ground(w, b_w.x, b_w.z - e, g_here);
                let gz1 = ground(w, b_w.x, b_w.z + e, g_here);
                let (sx, sz) = ((gx1 - gx0) / (2.0 * e), (gz1 - gz0) / (2.0 * e));
                // a step's edge is not a slope: a probe pair differing by more than a 1:1 grade is ignored
                let sx = if sx.abs() > 1.0 { 0.0 } else { sx };
                let sz = if sz.abs() > 1.0 { 0.0 } else { sz };
                V::new(-sx, 1.0, -sz).normalize()
            };
            let planted = self.contact[sd] >= 0.5 && (b_m.y - ball_rest_h < 0.05 || self.feet[sd].locked) && fw > 0.5;
            let f = &mut self.feet[sd];
            let target_b;
            if planted {
                if !f.locked {
                    f.locked = true;
                    // set down where the swing (with what is left of its offset) brought it, on the ground
                    let p = if self.started { b_w + f.off } else { b_w };
                    f.at = V::new(p.x, ground(w, p.x, p.z, self.at.y) + ball_rest_h, p.z);
                    f.off = V::default();
                    f.off_v = V::default();
                }
                let want = V::new(b_w.x, g_here + ball_rest_h, b_w.z);
                if let Some((from, to, t)) = f.step {
                    let t2 = t + dt;
                    let u = smooth(t2 / RESTEP_T);
                    let p = from.lerp(to, u) + UP * (RESTEP_LIFT * m::sin(PI * u));
                    f.step = if t2 >= RESTEP_T { None } else { Some((from, to, t2)) };
                    if f.step.is_none() {
                        f.at = to;
                    }
                    target_b = p;
                } else {
                    let flat = V::new(want.x - f.at.x, 0.0, want.z - f.at.z).length();
                    // re-step only when (nearly) still, one foot at a time
                    if flat > RESTEP && moving < 0.3 && !other_stepping[sd] {
                        f.step = Some((f.at, want, 0.0));
                    }
                    let g_at = ground(w, f.at.x, f.at.z, self.at.y);
                    target_b = V::new(f.at.x, (g_at + ball_rest_h).max(b_w.y + g_at - self.at.y), f.at.z);
                }
            } else {
                if f.locked {
                    f.locked = false;
                    f.step = None;
                    let want = b_w + V::new(0.0, g_here - self.at.y, 0.0);
                    // released from where the ball really was last tick (a planted foot the leg could not quite
                    // reach was short of its mark: the swing starts from the drawn foot, not the mark)
                    let drawn = self.at + rot(yaw_q, self.model_p[j.ball[sd]]);
                    f.off = if self.started { drawn - want } else { f.cur - want };
                    f.off_v = V::default();
                }
                // a long way to go (a knee left for a stride) is gone over longer: no whip of the leg
                let hl = RELEASE_HALF_LIFE + 0.5 * f.off.length();
                decay(&mut f.off, &mut f.off_v, hl, dt);
                target_b = b_w + V::new(0.0, g_here - self.at.y, 0.0) + f.off;
            }
            f.cur = target_b;
            // the sole turned to the ground as the foot comes down to it (fully within 2 cm, none from 10 cm up)
            let near = 1.0 - smooth((b_m.y - ball_rest_h - 0.02) / 0.08);
            f.align = if f.locked { 1.0 } else { near };
            f.align_v = 0.0;
            let tilt = {
                let ang = UP.angle_to(nrm).min(FOOT_SLOPE_MAX);
                let ax = UP.cross(nrm);
                if ax.length() > 1e-9 { q_axis(ax.normalize(), ang * f.align.clamp(0.0, 1.0)) } else { Q::IDENTITY }
            };
            let foot_w = mul(tilt, foot_anim_w);
            let a_rel = rot(tilt, a_rel_anim);
            let a_w = target_b + a_rel;
            // the feet's IK gives way to the animation through a stance change (no lock) and lying down; no foot
            // goes into the ground
            let anim = self.at + rot(yaw_q, a_m) + V::new(0.0, g_here - self.at.y, 0.0);
            let mut a_w = if fw >= 1.0 { a_w } else { anim.lerp(a_w, smooth(fw * 1.5)) };
            let g_ank = ground(w, a_w.x, a_w.z, self.at.y);
            a_w.y = a_w.y.max(g_ank + 0.06);
            ankle_t[sd] = rot(inv(yaw_q), a_w - self.at);
            foot_t[sd] = mul(inv(yaw_q), slerp(foot_anim_w, foot_w, fw));
            // how far the pelvis must come down for this leg to reach
            let hip = self.s_wp[j.thigh[sd]];
            let l1 = (self.s_wp[j.calf[sd]] - hip).length();
            let l2 = (self.s_wp[j.foot[sd]] - self.s_wp[j.calf[sd]]).length();
            let reach = (l1 + l2) * 0.9996;
            let d = ankle_t[sd] - hip;
            let hz = m::hypot2(d.x, d.z);
            if hz < reach {
                drop_need = drop_need.max(-d.y - (reach * reach - hz * hz).sqrt());
            }
        }
        {
            // the pelvis's drop follows what the legs need (a slope's lower foot, a step), eased both ways
            let target = drop_need.clamp(0.0, MAX_DROP);
            // (led by the need's own rate: a critically damped follow of a ramp lags it by 2 v / omega, which on a
            // slope left the planted foot 15 mm short of the ground)
            let om = if target > self.pelvis_drop { 30.0 } else { 18.0 };
            let rate = if self.started { (target - self.dbg[0].clamp(0.0, MAX_DROP)) / dt.max(1e-9) } else { 0.0 };
            let lead = (target + rate.max(0.0) * 2.0 / om).min(MAX_DROP);
            follow(&mut self.pelvis_drop, &mut self.pelvis_drop_v, lead, om, dt);
            self.dbg = [drop_need, self.pelvis_drop];
        }
        let drop_l = rot(inv(rw_root), V::new(0.0, -self.pelvis_drop, 0.0));
        pel_t = pel_t + drop_l;
        if self.pelvis_drop.abs() > 1e-9 {
            s.fk_into(&self.local, pel_t, &mut self.s_wr, &mut self.s_wp);
        }
        for sd in 0..2 {
            let (th, ca, fo) = (j.thigh[sd], j.calf[sd], j.foot[sd]);
            let hip = self.s_wp[th];
            let l1 = (self.s_wp[ca] - hip).length();
            let l2 = (self.s_wp[fo] - self.s_wp[ca]).length();
            // the knee's direction from the thigh's own frame (stable when the leg is straight)
            let pole = rot(self.s_wr[th], rot(inv(s.rest_world_r[th]), FWD));
            let knee = two_bone_mid(hip, ankle_t[sd], l1, l2, pole);
            let th_w = mul(Q::from_unit_vectors(rot(self.s_wr[th], UP), (knee - hip).normalize()), self.s_wr[th]);
            let ca_w0 = mul(th_w, self.local[ca]);
            let ca_w = mul(Q::from_unit_vectors(rot(ca_w0, UP), (ankle_t[sd] - knee).normalize()), ca_w0);
            let par = self.s_wr[s.parent[th].expect("thigh parent")];
            self.local[th] = mul(inv(par), th_w);
            self.local[ca] = mul(inv(th_w), ca_w);
            self.local[fo] = mul(inv(ca_w), foot_t[sd]);
        }
        s.fk_range(j.legs_range.0..j.legs_range.1, &self.local, &mut self.s_wr, &mut self.s_wp);

        // ---- 6. the rifle
        let (mr, mp) = (&self.s_wr, &self.s_wp);
        let r_eye = mp[j.eye] + rot(mr[j.eye], V::new(s.m16.right_eye_x, 0.0, 0.0));
        let aim_q = mul(q_axis(UP, rel_yaw), mul(q_axis(RIGHT, v.aim_pitch), q_axis(FWD, -v.cam_roll)));
        let aim_o = r_eye + rot(aim_q, FWD) * s.m16.eye_relief;
        let held_q = mul(mr[j.spine[2]], tab.weapon.0);
        let held_o = mp[j.spine[2]] + rot(mr[j.spine[2]], tab.weapon.1);
        let at_eye = (ads * (1.0 - port) * (ws + wk)).max(wp);
        let wq = slerp(held_q, align(aim_q, held_q), at_eye);
        let wo = held_o.lerp(aim_o, at_eye);
        // the rifle relative to the chest, inertialized with the pose (a stance reversed moves it without a pop)
        let (cq, cp) = (mr[j.spine[2]], mp[j.spine[2]]);
        let rel_q = mul(inv(cq), wq);
        let rel_p = rot(inv(cq), wo - cp);
        if jump_now {
            self.w_off = (qlog(mul(self.w_prev.0, inv(rel_q))), V::default(), self.w_prev.1 - rel_p, V::default());
        }
        decay(&mut self.w_off.0, &mut self.w_off.1, INERTIA_HALF_LIFE, dt);
        decay(&mut self.w_off.2, &mut self.w_off.3, INERTIA_HALF_LIFE, dt);
        let rel_q = mul(qexp(self.w_off.0), rel_q);
        let rel_p = rel_p + self.w_off.2;
        self.w_prev = (rel_q, rel_p);
        let wq = mul(cq, rel_q);
        let wo = cp + rot(cq, rel_p);
        self.weapon_m = (wq, wo);

        // ---- 7. hands on the rifle
        let grip_pts = [wo + rot(wq, s.m16.fore + SUPPORT), wo + rot(wq, s.m16.grip + V::new(0.014, 0.0, 0.0))];
        let hand_axes = HAND_AXES;
        let torso_turn = mul(self.s_wr[j.spine[2]], inv(s.rest_world_r[j.spine[2]]));
        let prone_arm = wp;
        for sd in 0..2 {
            let (ua, la, ha) = (j.upper[sd], j.lower[sd], j.hand[sd]);
            let (ax, pn) = hand_axes[sd];
            // the hand's model rotation: its own frame's +Y (the bone) onto `ax`, its palm normal onto `pn`
            let hand_w = frame_to_frame(UP, self.palm_n[sd], rot(wq, ax), rot(wq, pn));
            let wrist = grip_pts[sd] - rot(hand_w, self.palm_pt[sd]);
            // a hand sent elsewhere (job 3's reload: the magazine well, a pouch), blended by its weight
            let (hand_w, wrist) = match self.hand_target[sd] {
                Some((q, p, wt)) if wt > 0.0 => {
                    let wt = wt.min(1.0);
                    let q = align(q, hand_w);
                    let pw = p - rot(q, self.palm_pt[sd]);
                    (slerp(hand_w, q, wt), wrist.lerp(pw, wt))
                }
                _ => (hand_w, wrist),
            };
            let sh = self.s_wp[ua];
            let l1 = (self.s_wp[la] - sh).length();
            let l2 = (self.s_wp[ha] - self.s_wp[la]).length();
            let pole_stand = rot(torso_turn, s.elbow_pole[sd][0]);
            // (turned from the one direction to the other along the shorter arc: a straight blend of two directions
            // far apart passes near nothing, and the elbow flips there)
            let pole = {
                let a = pole_stand.normalize();
                let b = s.elbow_pole[sd][1].normalize();
                rot(slerp(Q::IDENTITY, Q::from_unit_vectors(a, b), prone_arm.min(1.0)), a)
            };
            let elbow = two_bone_mid(sh, wrist, l1, l2, pole);
            // the arm's roll from its rest carried by the clavicle (not from any clip: the arms are the rifle's)
            let up_b = mul(self.s_wr[j.clav[sd]], s.rest_r[ua]);
            let up_w = mul(Q::from_unit_vectors(rot(up_b, UP), (elbow - sh).normalize()), up_b);
            let lo_w0 = mul(up_w, s.rest_r[la]);
            let lo_w = mul(Q::from_unit_vectors(rot(lo_w0, UP), (wrist - elbow).normalize()), lo_w0);
            let par = self.s_wr[s.parent[ua].expect("upperarm parent")];
            self.local[ua] = mul(inv(par), up_w);
            self.local[la] = mul(inv(up_w), lo_w);
            self.local[ha] = mul(inv(lo_w), hand_w);
            // the twist bones: the forearm's half of the hand's roll, the upper arm's shoulder half held back
            let tl = twist_y(s.rest_r[ha], self.local[ha]);
            self.local[j.twist_lo[sd]] = mul(s.rest_r[j.twist_lo[sd]], q_axis(UP, 0.5 * tl));
            let tu = twist_y(s.rest_r[ua], self.local[ua]);
            self.local[j.twist_up[sd]] = mul(s.rest_r[j.twist_up[sd]], q_axis(UP, -0.5 * tu));
        }
        // ---- 8. the last guard: no joint of the drawn pose turns faster than its cap in a step (the legs' a little
        // above the clips' own fastest ankle and toe, everything else the acceptance's 9 rad/s); a pop the layers above
        // missed becomes a swing of a few ticks. The arms follow the rifle by IK exactly: not capped.
        if self.started {
            for k in 0..n {
                if j.arm[k] {
                    continue;
                }
                let cap = if j.leg[k] { LEG_RATE_CAP } else { RATE_CAP } * dt;
                let a = self.prev_final[k].angle_to(self.local[k]);
                if a > cap {
                    self.local[k] = slerp(self.prev_final[k], align(self.local[k], self.prev_final[k]), cap / a);
                    self.capped += 1;
                }
            }
        }
        self.prev_final.copy_from_slice(&self.local);
        s.fk_into(&self.local, pel_t, &mut self.model_r, &mut self.model_p);
        self.pelvis_t = pel_t;
        self.started = true;
    }
}

/// Gait blend weights (still, slow, middle, fast) and the cadence (steps a second) for a speed, between the three
/// clips' speeds `v` and cadences `f`. Below the slowest clip the stride shortens and the cadence falls (as people
/// walk slowly: about the square root of the speed).
fn gait_weights(speed: f64, v: [f64; 3], f: [f64; 3]) -> ([f64; 4], f64) {
    let still = 1.0 - smooth(speed / 0.35);
    if speed <= v[0] {
        let steps = f[0] * (0.55 + 0.45 * (speed / v[0]).sqrt());
        return ([still, 1.0 - still, 0.0, 0.0], steps);
    }
    if speed <= v[1] {
        let a = (speed - v[0]) / (v[1] - v[0]);
        return ([0.0, 1.0 - a, a, 0.0], f[0] + (f[1] - f[0]) * a);
    }
    let a = ((speed - v[1]) / (v[2] - v[1])).min(1.0);
    let steps = f[1] + (f[2] - f[1]) * a;
    ([0.0, 0.0, 1.0 - a, a], if speed > v[2] { f[2] * speed / v[2] } else { steps })
}
