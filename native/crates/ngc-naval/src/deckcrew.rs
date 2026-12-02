//! `game/js/units/naval/deckcrew.js`, the simulation side: the flight-deck crew's behaviour (`crewUpdater`): each
//! person's mode (idle with breathing and a look round, walking a loop, marching where deck ops put him, signalling,
//! kneeling at a wheel, the LSO, driving the fantail tug, talking), clearing out from under a helicopter or jet (and
//! drifting back to the post), stepping aside round someone on foot; out of it come each person's pose parameters
//! (`pose(i, x, y, z, yaw, lean, drop, aL, aR, aLz, aRz, lL, lR)`): the instanced figures and their matrices are the
//! renderer's. Creation draws from navkit.js's `rng(seed)` as the JS does (the skin tone's die included).
//!
//! Frame: the ship's (x starboard, y up, z aft). `ALBATROSS_CREW` is buildAlbatross's list.

use crate::seamotion::Lcg;
use ngc_core::jsmath::{atan2, hypot2, max, min, sin};

/// `JERSEY`: the jersey colours (USN 1980).
pub const JERSEY: [(&str, u32); 8] = [
    ("yellow", 0xe8c21c),
    ("blue", 0x2a52b8),
    ("green", 0x2f8a3a),
    ("red", 0xc0281e),
    ("purple", 0x6a2c8c),
    ("brown", 0x6b4423),
    ("white", 0xe8e8e2),
    ("cyan", 0x40d8ff),
];

/// What a person is doing (`p.mode`; anything else is idle).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrewMode {
    Idle,
    Walk,
    March,
    Signal,
    Kneel,
    Lso,
    Seated,
    Talk,
}
impl CrewMode {
    pub fn of(s: Option<&str>) -> CrewMode {
        match s {
            Some("walk") => CrewMode::Walk,
            Some("march") => CrewMode::March,
            Some("signal") => CrewMode::Signal,
            Some("kneel") => CrewMode::Kneel,
            Some("lso") => CrewMode::Lso,
            Some("seated") => CrewMode::Seated,
            Some("talk") => CrewMode::Talk,
            _ => CrewMode::Idle,
        }
    }
}

/// A person on deck (the JS member object).
#[derive(Clone, Debug, PartialEq)]
pub struct CrewMember {
    pub x: f64,
    pub z: f64,
    pub y: f64,
    pub yaw: f64,
    pub jersey: &'static str,
    pub mode: CrewMode,
    pub path: Vec<[f64; 2]>,
    pub speed: f64,
    pub hands: bool,
    /// A deck-ops director (0: taxi, 1: catapult): placed by deck ops, never pushed.
    pub director: Option<u8>,
    pub ph: f64,
    pub look: f64,
    pub look_t: f64,
    pub seg: usize,
    pub s: f64,
    pub x0: f64,
    pub z0: f64,
    pub yaw0: f64,
    /// `p.fled` (undefined: 0).
    pub fled: f64,
    /// `p.yawS` (undefined until the first idle frame).
    pub yaw_s: Option<f64>,
    /// `p.ySeat`.
    pub y_seat: f64,
}

/// One person's pose parameters for the frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f64,
    pub lean: f64,
    pub drop: f64,
    pub a_l: f64,
    pub a_r: f64,
    pub a_lz: f64,
    pub a_rz: f64,
    pub l_l: f64,
    pub l_r: f64,
}

/// `avoid(x, z) -> [dx, dz] | null` with its `soft` radius (someone on foot: step aside; without: clear out).
pub struct Avoid<'a> {
    pub f: &'a dyn Fn(f64, f64) -> Option<[f64; 2]>,
    pub soft: Option<f64>,
}
impl Avoid<'_> {
    #[inline]
    fn soft(&self) -> Option<f64> {
        self.soft.filter(|&r| r != 0.0 && !r.is_nan())
    }
}

/// How a member is given (buildAlbatross's list): place, heading, jersey, mode, path, speed, hands, director, y.
#[derive(Clone, Copy, Debug)]
pub struct CrewSpec {
    pub x: f64,
    pub z: f64,
    pub yaw: Option<f64>,
    pub jersey: &'static str,
    pub mode: Option<&'static str>,
    pub path: &'static [[f64; 2]],
    pub speed: Option<f64>,
    pub hands: bool,
    pub director: Option<u8>,
    pub y: Option<f64>,
}
const fn m(x: f64, z: f64, yaw: f64, jersey: &'static str, mode: Option<&'static str>) -> CrewSpec {
    CrewSpec { x, z, yaw: Some(yaw), jersey, mode, path: &[], speed: None, hands: false, director: None, y: None }
}
const fn h(x: f64, z: f64, yaw: f64, jersey: &'static str) -> CrewSpec {
    CrewSpec { hands: true, ..m(x, z, yaw, jersey, None) }
}
const fn walk(jersey: &'static str, path: &'static [[f64; 2]], speed: f64) -> CrewSpec {
    CrewSpec {
        x: path[0][0],
        z: path[0][1],
        yaw: None,
        jersey,
        mode: Some("walk"),
        path,
        speed: Some(speed),
        hands: false,
        director: None,
        y: None,
    }
}
const DECK: f64 = crate::albatross::DECK;
const LSO_Y: f64 = DECK - 0.22;
/// buildAlbatross's crew, in order (the seated tug driver and the two deck-ops directors last).
pub const ALBATROSS_CREW: [CrewSpec; 36] = [
    m(-9.4, -4.2, 0.8, "green", Some("kneel")),
    m(4.0, -12.0, -0.5, "green", None),
    m(-9.6, -10.0, 0.5, "yellow", Some("signal")),
    m(-9.3, 1.5, 0.3, "green", Some("talk")),
    h(3.9, 1.2, -0.6, "white"),
    m(-8.6, -48.4, 0.4, "blue", Some("talk")),
    m(-9.0, -47.4, -2.6, "blue", None),
    h(-9.6, -36.4, 1.4, "white"),
    h(12.6, -44.0, 2.0, "brown"),
    m(12.8, -30.5, 1.4, "red", Some("talk")),
    m(11.6, -18.8, 3.0, "purple", Some("talk")),
    m(4.8, -21.0, 0.6, "green", None),
    h(6.3, -3.8, 2.8, "yellow"),
    m(7.2, 1.2, -1.6, "white", None),
    m(6.6, 3.0, -1.5, "blue", Some("talk")),
    m(7.1, 9.0, -2.8, "red", None),
    m(5.0, 22.0, 1.8, "brown", None),
    m(6.2, 34.0, 2.6, "purple", None),
    m(6.5, 27.6, -1.4, "blue", Some("kneel")),
    m(5.1, 41.5, -1.2, "blue", Some("kneel")),
    m(12.6, 54.0, 0.4, "red", Some("talk")),
    m(12.2, 37.6, 1.2, "purple", Some("kneel")),
    m(4.4, 48.8, -0.4, "yellow", Some("signal")),
    m(-12.5, 47.0, 0.2, "green", None),
    h(-12.8, 36.5, 1.1, "green"),
    CrewSpec { y: Some(LSO_Y), ..m(-15.2, 42.0, std::f64::consts::PI - 0.15, "white", Some("lso")) },
    CrewSpec { y: Some(LSO_Y), ..m(-14.6, 44.2, std::f64::consts::PI + 0.2, "white", None) },
    CrewSpec { y: Some(LSO_Y), ..m(-16.0, 44.8, std::f64::consts::PI, "white", Some("talk")) },
    walk("blue", &[[4.4, -48.0], [4.4, -6.0], [6.6, -4.0], [6.6, 16.0], [6.6, -4.0], [4.4, -6.0]], 1.3),
    walk("yellow", &[[3.8, 18.0], [3.8, 46.0], [3.8, 18.0]], 1.1),
    walk("green", &[[-9.0, -52.0], [2.0, -52.0], [-9.0, -52.0]], 1.4),
    walk("purple", &[[12.8, -34.0], [12.8, -12.0], [12.8, -34.0]], 0.9),
    walk("brown", &[[13.5, 18.0], [13.5, 54.0], [13.5, 18.0]], 1.2),
    // the tug's driver (no y: 0; no place: the seat), then the taxi director and the cat director (yellow)
    CrewSpec {
        x: f64::NAN,
        z: f64::NAN,
        yaw: None,
        jersey: "blue",
        mode: Some("seated"),
        path: &[],
        speed: None,
        hands: false,
        director: None,
        y: None,
    },
    CrewSpec { director: Some(0), y: Some(DECK), ..m(6.3, -3.8, 2.8, "yellow", None) },
    CrewSpec { director: Some(1), y: Some(DECK), ..m(-9.6, -1.0, 0.6, "yellow", None) },
];

/// The crew (`createCrew(members, { seed })`'s simulation).
#[derive(Clone, Debug, PartialEq)]
pub struct DeckCrew {
    pub members: Vec<CrewMember>,
    /// The skin-tone die of each (the renderer picks the tone: classic `SKIN[r * 4 | 0]`, figures `SKIN_LP[r * 5 | 0]`).
    pub skin: Vec<f64>,
    /// The last frame's poses, in the members' order.
    pub poses: Vec<Pose>,
}

impl DeckCrew {
    /// `createCrew(members, { seed })`: each person's phase, look timer, walking speed if none and skin tone drawn in
    /// order; `y` and `yaw` default to the deck level the caller gave (buildAlbatross: DECK, but not for the seated
    /// driver) and 0; then the first `update(0, 0)` (`seat`: the tug's seat).
    pub fn new(specs: &[CrewSpec], seed: f64, deck_y: f64, seat: [f64; 4]) -> DeckCrew {
        let mut r = Lcg::new(seed);
        let mut members = Vec::with_capacity(specs.len());
        let mut skin = Vec::with_capacity(specs.len());
        for s in specs {
            // buildAlbatross: `p.y ??= DECK` for its list (the seated driver and the directors are pushed after it)
            let y = s.y.unwrap_or(if s.mode == Some("seated") { 0.0 } else { deck_y });
            let ph = r.draw() * 100.0;
            let look_t = r.draw() * 6.0;
            let speed = match s.speed {
                Some(v) => v,
                None => 1.2 + r.draw() * 0.3,
            };
            let yaw = s.yaw.unwrap_or(0.0);
            members.push(CrewMember {
                x: s.x,
                z: s.z,
                y,
                yaw,
                jersey: s.jersey,
                mode: CrewMode::of(s.mode),
                path: s.path.to_vec(),
                speed,
                hands: s.hands,
                director: s.director,
                ph,
                look: 0.0,
                look_t,
                seg: 0,
                s: 0.0,
                x0: s.x,
                z0: s.z,
                yaw0: yaw,
                fled: 0.0,
                yaw_s: None,
                y_seat: 0.0,
            });
            skin.push(r.draw());
        }
        let mut c = DeckCrew { members, skin, poses: Vec::new() };
        c.update(0.0, None, seat);
        c
    }

    /// `crew.update(dt, t, avoid)`: every person's frame; their poses in order.
    pub fn update(&mut self, dt: f64, avoid: Option<&Avoid>, seat: [f64; 4]) -> &[Pose] {
        let mut out = Vec::with_capacity(self.members.len());
        for p in self.members.iter_mut() {
            p.ph += dt;
            let (mut x, mut z, mut yaw) = (p.x, p.z, p.yaw);
            // (the JS declares them all with their defaults; every branch then sets the arms)
            #[allow(unused_assignments)]
            let (mut lean, mut drop, mut a_l, mut a_r, mut a_lz, mut a_rz, mut l_l, mut l_r) =
                (0.0, 0.0, 0.0, 0.0, 0.06, 0.06, 0.0, 0.0);
            // directors are placed by deckops.js; pedestrians use the soft avoidance below
            let push = if p.mode != CrewMode::Seated && p.director.is_none() {
                avoid.filter(|a| a.soft().is_none()).and_then(|a| (a.f)(x, z))
            } else {
                None
            };
            if let Some(push) = push {
                // clear the area: walk briskly away, crouched against the downwash
                let mut len = hypot2(push[0], push[1]);
                if len == 0.0 || len.is_nan() {
                    len = 1.0;
                }
                let sp = 2.4 * dt;
                p.x += push[0] / len * sp;
                p.z += push[1] / len * sp;
                x = p.x;
                z = p.z;
                p.yaw = atan2(-push[0], -push[1]);
                yaw = p.yaw;
                p.fled = 4.0;
                let w = p.ph * 9.0;
                lean = -0.25;
                l_l = sin(w) * 0.6 - lean;
                l_r = -sin(w) * 0.6 - lean;
                a_l = -l_l * 0.5;
                a_r = l_l * 0.5;
                out.push(Pose { x, y: p.y, z, yaw, lean, drop: 0.04, a_l, a_r, a_lz, a_rz, l_l, l_r });
                continue;
            }
            if p.fled > 0.0 {
                // drift back to the post once it is clear
                p.fled -= dt;
                if p.fled <= 0.0 && p.mode != CrewMode::Walk {
                    let dx = p.x0 - p.x;
                    let dz = p.z0 - p.z;
                    let d = hypot2(dx, dz);
                    if d > 0.3 {
                        p.fled = 0.01;
                        let sp = min(d, 1.3 * dt);
                        p.x += dx / d * sp;
                        p.z += dz / d * sp;
                        p.yaw = atan2(-dx, -dz);
                        let w = p.ph * 6.5;
                        l_l = sin(w) * 0.5;
                        out.push(Pose {
                            x: p.x,
                            y: p.y,
                            z: p.z,
                            yaw: p.yaw,
                            lean: 0.0,
                            drop: 0.0,
                            a_l: -l_l * 0.6,
                            a_r: l_l * 0.6,
                            a_lz,
                            a_rz,
                            l_l,
                            l_r: -l_l,
                        });
                        continue;
                    } else {
                        p.yaw = p.yaw0;
                    }
                }
            }
            match p.mode {
                CrewMode::Walk => {
                    let n = p.path.len();
                    let a = p.path[p.seg];
                    let b = p.path[(p.seg + 1) % n];
                    let dx = b[0] - a[0];
                    let dz = b[1] - a[1];
                    let mut l = hypot2(dx, dz);
                    if l == 0.0 || l.is_nan() {
                        l = 1.0;
                    }
                    p.s += p.speed * dt;
                    if p.s >= l {
                        p.s -= l;
                        p.seg = (p.seg + 1) % n;
                    }
                    // (the segment's ends as they were at the start of the frame, even when it just moved on)
                    let k = p.s / l;
                    p.x = a[0] + dx * k;
                    x = p.x;
                    p.z = a[1] + dz * k;
                    z = p.z;
                    yaw = atan2(-dx, -dz);
                    let w = p.ph * p.speed * 5.2;
                    l_l = sin(w) * 0.5;
                    l_r = -l_l;
                    a_l = -l_l * 0.7;
                    a_r = l_l * 0.7;
                    drop = -ngc_core::jsmath::cos(w).abs() * 0.03 + 0.03;
                }
                CrewMode::March => {
                    let w = p.ph * 6.2;
                    l_l = sin(w) * 0.5;
                    l_r = -l_l;
                    a_l = -l_l * 0.7;
                    a_r = l_l * 0.7;
                    drop = -ngc_core::jsmath::cos(w).abs() * 0.03 + 0.03;
                }
                CrewMode::Signal => {
                    let w = p.ph * 2.6;
                    a_l = 2.6 + sin(w) * 0.5;
                    a_r = 2.6 - sin(w) * 0.5;
                    a_lz = 0.3;
                    a_rz = 0.3;
                    lean = 0.03;
                    yaw += sin(p.ph * 0.3) * 0.2;
                }
                CrewMode::Kneel => {
                    drop = 0.3;
                    lean = -0.25;
                    l_l = 0.88 + 0.25;
                    l_r = -0.88 + 0.25;
                    a_l = 1.1 + sin(p.ph * 3.0) * 0.2;
                    a_r = 1.2 - sin(p.ph * 3.3) * 0.2;
                }
                CrewMode::Lso => {
                    a_r = 1.9 + sin(p.ph * 0.7) * 0.08;
                    a_rz = 0.1;
                    a_l = -0.2;
                    yaw += sin(p.ph * 0.4) * 0.15;
                }
                CrewMode::Seated => {
                    // driving a tractor: the seat (x, y, z, yaw) in the ship frame
                    let a = seat;
                    p.x = a[0];
                    x = a[0];
                    p.z = a[2];
                    z = a[2];
                    yaw = a[3];
                    p.y_seat = a[1];
                    drop = 0.42;
                    l_l = 1.45;
                    l_r = 1.45;
                    a_l = 0.9 + sin(p.ph * 1.3) * 0.05;
                    a_r = 0.9;
                    a_lz = 0.12;
                    a_rz = 0.12;
                }
                CrewMode::Talk => {
                    a_r = 0.6 + max(0.0, sin(p.ph * 1.7)) * 0.7;
                    a_rz = 0.25;
                    a_l = sin(p.ph * 0.9) * 0.1;
                    yaw += sin(p.ph * 0.5) * 0.25;
                }
                CrewMode::Idle => {
                    // idle: breathing, a weight shift now and then, look around
                    p.look_t -= dt;
                    if p.look_t <= 0.0 {
                        p.look_t = 3.0 + (p.ph * 7.3 % 6.0);
                        p.look = ((p.ph * 13.7) % 1.6) - 0.8;
                    }
                    let sh = sin(p.ph * 0.37);
                    l_l = sh * 0.05;
                    l_r = -sh * 0.05;
                    a_l = sin(p.ph * 1.1) * 0.03;
                    a_r = -a_l;
                    lean = sin(p.ph * 1.6) * 0.012;
                    let ys = p.yaw_s.unwrap_or(0.0);
                    p.yaw_s = Some(ys + (p.look - p.yaw_s.unwrap_or(0.0)) * min(1.0, dt * 1.5));
                    yaw += p.yaw_s.unwrap();
                    if p.hands {
                        a_l = -0.2;
                        a_r = -0.2;
                        a_lz = 0.5;
                        a_rz = 0.5;
                    }
                }
            }
            // someone on foot (or a vehicle) close by: step aside onto a circle round him (only the drawn spot moves)
            if let Some(a) = avoid
                && let Some(soft) = a.soft()
                && p.mode != CrewMode::Seated
                && let Some(s) = (a.f)(x, z)
            {
                let mut d = hypot2(s[0], s[1]);
                if d == 0.0 || d.is_nan() {
                    d = 0.01;
                }
                let k = soft / d;
                x += s[0] * (k - 1.0);
                z += s[1] * (k - 1.0);
            }
            let y = if p.mode == CrewMode::Seated { p.y_seat } else { p.y };
            out.push(Pose { x, y, z, yaw, lean, drop, a_l, a_r, a_lz, a_rz, l_l, l_r });
        }
        self.poses = out;
        &self.poses
    }
}
