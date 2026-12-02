//! The CH-53D Sea Stallion (USMC, 1980) as data: **a native unit with no JS source** (the roster's second wave,
//! roster2.md job C; findings/native-roster-air2.md). No NATOPS manual of the CH-53A/D was found open, so the outline is
//! traced from the CC BY 3.0 vector three-view on Wikimedia Commons ([`crate::ch53dtrace`]) and every part the
//! government's documents give is built from them instead, each constant with its source ([`ch53d`]):
//! - **Sikorsky SER 651195** (1973, for NAVAIR, distribution unlimited): the cabin's cross-section from its table 1 (62
//!   stringers' butt lines and waterlines, constant from FS 162 to FS 522: [`CABIN_SECTION`]) and the stations of the
//!   structure (the cockpit, the doors, the ramp's hinge at FS 522, the ramp area to FS 689.5, the fold hinge);
//! - **NASA TM-81238** (1980) table 1, Sikorsky's data: the rotors (radius, chord, blades, speed, the shaft's 5 degree
//!   tilt), the hubs' places (the tail rotor's puts its hub 0.53 m lower than the Commons drawing draws it: the pylon is
//!   built to NASA), the c.g., the pilot's station;
//! - the US Navy's fact file: the cabin (30 x 7.5 x 6.5 ft), the loads, the crew.
//!
//! Subject: BuNo 157173, CJ-24, HMH-461, aboard USS Iwo Jima in October 1980 (the dated Commons photo): no refuelling
//! probe, sponsons without external tanks, the 1980 USMC green with black MARINES, 24, CJ and the BuNo.
//!
//! Frame: x right, y up, z aft (nose -z), metres; z 0 at the main rotor shaft (FS 336.4), y 0 on the ground (WL 69):
//! [`ch53d::fs`] and [`ch53d::wl`] turn the aircraft's stations into it.
//!
//! Levels (the game's scheme, as the CH-46 and the AH-1T): every near mesh dissolves out by [`ch53d::FAR_AT`] m, and a
//! far level (the hull, the upper fairing, the sponsons, the nacelles and the pylon, coarse, one draw) takes over.
//!
//! Published as data: the crew's and the 37 troops' stations ([`stations`]), the cabin and what fits in it
//! ([`CABIN`], [`LOADS`]).

use crate::ah1tmodel::{Axis, Loft, Rotor, loft_geo, name_decal, phis, round_tube, side_x, stops, wing_rows};
use crate::ch53dtrace;
use crate::lod::{self, LodEntry};
use crate::loftsurf::Surface;
use crate::meshkit::{self as k, CanvasTex};
use crate::rotarykit::{BOpts, Bucket, b_mat, canvas, cyl_x, cyl_y, decal, glass, group, m_mat, ring_geo, rot};
use crate::rotarykit::{side_decal, slab3, smooth, sph_g};
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::three::{ObjId, Vector3};
use ngc_geo::gamemats::{DetailSpec, Opts, Rk};
use ngc_geo::loftkit::{Sampler, Track, pl, sampler, track};
use ngc_geo::{BufferGeometry, Model, Side};
use std::f64::consts::{PI, TAU};

/// The dimension table, in model metres (findings/native-roster-air2.md "Dimensions"). "SER" = Sikorsky SER 651195;
/// "TM" = NASA TM-81238 table 1; "fact file" = the US Navy's; "drawn" = measured off the Commons three-view at its
/// 19.51 px/m (SVG units; the trace's 78.04 px/m).
pub mod ch53d {
    use std::f64::consts::PI;
    /// one inch
    pub const IN: f64 = 0.0254;
    /// TM: the main rotor shaft's station (the c.g. FS 332.0 plus the hub's 0.368 ft aft of it)
    pub const FS_SHAFT: f64 = 336.4;
    /// the ground's waterline: TM's tail rotor hub WL 272.0 plus its 8.0 ft radius is the top of the tail rotor, 24 ft
    /// 11 in above the ground (fact file: the height); the drawing puts the keel (SER: WL 87) 0.50 m above its ground
    /// line, 0.46 m by this
    pub const WL_GROUND: f64 = 69.0;
    /// a fuselage station (in) in the model frame's z
    pub const fn fs(f: f64) -> f64 {
        (f - FS_SHAFT) * IN
    }
    /// a waterline (in) in the model frame's y
    pub const fn wl(w: f64) -> f64 {
        (w - WL_GROUND) * IN
    }
    pub const GROUND: f64 = 0.0;
    /// drawn: the nose's tip (FS 94.3)
    pub const NOSE_Z: f64 = -6.15;
    /// SER: the constant cabin section, FS 162 (the cockpit's aft bulkhead) to FS 522 (the aft cabin frame, the
    /// ramp's hinge): 360 in, the fact file's 30 ft cabin
    pub const CABIN: [f64; 2] = [fs(162.0), fs(522.0)];
    /// SER table 1: the roof (WL 191), the keel (WL 87), the half width (BL 53)
    pub const ROOF: f64 = wl(191.0);
    pub const KEEL: f64 = wl(87.0);
    pub const HALF_W: f64 = 53.0 * IN;
    /// the cargo floor: the fact file's 6.5 ft headroom under the roof's frames (3 in deep: estimated) puts it at WL
    /// 110; its 7.5 ft width between the troop seats' rails. **Derived, not read off a loading figure.**
    pub const FLOOR: f64 = wl(110.0);
    pub const FLOOR_HALF: f64 = 7.5 * 12.0 * IN / 2.0;
    /// SER: the ramp hinged at FS 522; drawn: the ramp's aft edge (z 6.89, FS 607.7) and the aft cargo door's end at
    /// FS 689.5 (SER: the channel's open section, filled by the ramp, tapers to FS 689.5)
    pub const RAMP_Z: [f64; 3] = [fs(522.0), 6.89, fs(689.5)];
    /// the ramp lowered until its edge rests on the ground (measured on the model)
    pub const RAMP_OPEN: f64 = 34.6 * PI / 180.0;
    /// the aft cargo door swung up into the tail cone (the angle: estimated)
    pub const DOOR_OPEN: f64 = 22.0 * PI / 180.0;
    /// SER: the tail pylon's fold hinge
    pub const FOLD_Z: f64 = fs(746.0);
    /// SER: the personnel door FS 182-222 (right), the escape hatch FS 197-222 (left, 24 x 32 in)
    pub const DOOR_R: [f64; 2] = [fs(182.0), fs(222.0)];
    pub const HATCH_L: [f64; 2] = [fs(197.0), fs(222.0)];
    /// TM: main rotor radius 11.01 m (36.11 ft; the fact file's 72 ft 3 in), chord 0.66 m, six blades, -6 deg twist
    pub const R: f64 = 11.01;
    pub const CHORD: f64 = 0.66;
    pub const BLADES: usize = 6;
    pub const TWIST: f64 = -6.0 * PI / 180.0;
    /// TM: the hub 7.81 ft above the c.g. (WL 163.3): WL 257.0 (TM's metric column reads 2.438 m: WL 259.3; the
    /// English kept, as for the tail rotor: both columns differ by the same 0.058 m)
    pub const HUB: [f64; 3] = [0.0, wl(257.0), 0.0];
    /// TM: the shaft tilted 5 deg forward
    pub const SHAFT_TILT: f64 = 5.0 * PI / 180.0;
    /// TM: 19.3 rad/s (184 rpm) at 100 % Nr
    pub const OMEGA: f64 = 19.3;
    /// TM: the tail rotor hub 44.85 ft aft of the c.g. (FS 870.2), 2.8 ft left, 9.06 ft above it (WL 272.0)
    pub const TR_HUB: [f64; 3] = [-0.853, wl(272.0), fs(870.2)];
    /// TM: tail rotor radius 2.44 m (8.0 ft), chord 0.391 m, four blades, 82.9 rad/s
    pub const TR_R: f64 = 2.44;
    pub const TR_CHORD: f64 = 0.391;
    pub const TR_OMEGA: f64 = 82.9;
    /// drawn: the wheels (side and front views): nose twin wheels, main twin wheels under each sponson
    pub const WHEEL_R: f64 = 0.32;
    pub const NOSE_WHEEL: [f64; 2] = [0.13, -5.38];
    pub const MAIN_WHEEL: [f64; 3] = [1.68, 1.98, 1.86];
    /// drawn: the sponsons (side view z -2.68..3.43; front view y 0.58..1.64 and out to 2.38: the side view draws its
    /// top at 1.71, the front view at 1.62..1.66; the top view ends it 0.8 m short of the side view: masked there)
    pub const SPONSON: [f64; 5] = [-2.68, 3.43, 0.58, 1.64, 2.38];
    /// drawn: the engine nacelles (side view z -3.40..0.36, y 2.55..3.52; front view centre x 1.70)
    pub const ENGINE: [f64; 5] = [-3.40, 0.36, 3.035, 0.485, 1.70];
    /// drawn: the dorsal fairing over the tail rotor's drive shaft (top 3.31, half width 0.10)
    pub const SHAFT_FAIRING: [f64; 4] = [3.45, 11.2, 3.31, 0.10];
    /// the levels' switch distance (a larger aircraft than the CH-46's 700 m)
    pub const FAR_AT: f64 = 900.0;
}
use ch53d as C;

/// SER 651195 table 1: the cabin's right half, stringer by stringer from the roof's centre to the keel's (BL, WL, in;
/// stringers 1 to 32, FS 162-182; the section holds to FS 522). Stringer 7's WL reads 197.62 in the scan: 187.62 (it
/// lies between 191.0 and 184.0).
pub const CABIN_SECTION: [(f64, f64); 32] = [
    (0.0, 191.0),
    (7.0, 191.0),
    (13.0, 191.0),
    (20.0, 191.0),
    (26.0, 191.0),
    (31.81, 191.0),
    (37.59, 187.62),
    (43.50, 184.0),
    (47.56, 180.0),
    (50.42, 174.5),
    (53.0, 169.0),
    (53.0, 163.0),
    (53.0, 157.0),
    (53.0, 151.0),
    (53.0, 145.0),
    (53.0, 139.0),
    (53.0, 133.0),
    (53.0, 127.0),
    (53.0, 121.0),
    (53.0, 115.0),
    (53.0, 109.0),
    (53.0, 103.0),
    (50.84, 97.0),
    (48.0, 92.0),
    (42.12, 88.69),
    (35.70, 87.0),
    (29.28, 87.0),
    (22.86, 87.0),
    (16.44, 87.0),
    (10.96, 87.0),
    (5.48, 87.0),
    (0.0, 87.0),
];

// ------------------------------------------------------------------------------------------------ the stations

/// A station published as data: who or what sits there, where (the seat's reference point: the cushion's top, centre),
/// which way they face, their eye (crew), and the source.
#[derive(Clone, Debug)]
pub struct Station {
    pub name: String,
    pub role: &'static str,
    pub pos: [f64; 3],
    pub facing: [f64; 3],
    pub eye: Option<[f64; 3]>,
    pub source: &'static str,
}

/// The pilot's design eye: TM's "pilot station" (FS 142.4, WL 171.5); its butt line is not given (0.61 m: estimated).
pub const PILOT_EYE: [f64; 3] = [0.61, C::wl(171.5), C::fs(142.4)];

/// The crew (the fact file: two pilots and one aircrewman) and the 37 troops (the fact file's load), in that order.
/// The troops sit on the sidewall seats facing inboard: 19 on the left from FS 180 aft, 18 on the right aft of the
/// personnel door (the seats' pitch, 0.47 and 0.43 m: estimated, to seat the fact file's 37 in the 30 ft cabin).
pub fn stations() -> Vec<Station> {
    let mut v = vec![
        Station {
            name: "pilot".into(),
            role: "pilot, right seat: the flight controls (the USMC aircraft commander's seat)",
            pos: [PILOT_EYE[0], PILOT_EYE[1] - 0.78, PILOT_EYE[2] + 0.12],
            facing: [0.0, 0.0, -1.0],
            eye: Some(PILOT_EYE),
            source: "NASA TM-81238 table 1 (FS, WL); BL estimated",
        },
        Station {
            name: "copilot".into(),
            role: "copilot, left seat: the flight controls",
            pos: [-PILOT_EYE[0], PILOT_EYE[1] - 0.78, PILOT_EYE[2] + 0.12],
            facing: [0.0, 0.0, -1.0],
            eye: Some([-PILOT_EYE[0], PILOT_EYE[1], PILOT_EYE[2]]),
            source: "mirror of the pilot's (TM-81238)",
        },
        Station {
            name: "crew chief".into(),
            role: "aircrewman / crew chief: the forward personnel door on the right (FS 182-222), the hoist and the cabin",
            pos: [1.05, C::FLOOR + 0.45, C::fs(200.0)],
            facing: [1.0, 0.0, 0.0],
            eye: Some([1.05, C::FLOOR + 1.15, C::fs(200.0)]),
            source: "SER 651195 (the door's stations); the seat's place estimated",
        },
    ];
    let seat_y = C::FLOOR + 0.40;
    for i in 0..19 {
        let z = -3.95 + i as f64 * 0.475;
        v.push(Station {
            name: format!("troop L{}", i + 1),
            role: "troop seat, left sidewall, facing inboard",
            pos: [-1.12, seat_y, z],
            facing: [1.0, 0.0, 0.0],
            eye: None,
            source: "fact file (37 troops); the cabin from SER 651195; the pitch estimated",
        });
    }
    for i in 0..18 {
        let z = -2.70 + i as f64 * (7.30 / 17.0);
        v.push(Station {
            name: format!("troop R{}", i + 1),
            role: "troop seat, right sidewall, facing inboard",
            pos: [1.12, seat_y, z],
            facing: [-1.0, 0.0, 0.0],
            eye: None,
            source: "fact file (37 troops); the cabin from SER 651195; the pitch estimated",
        });
    }
    v
}

/// The cargo compartment as published and placed: (z0, z1, floor y, floor half width, headroom). The fact file's 30 x
/// 7.5 x 6.5 ft; SER's FS 162-522.
pub const CABIN: [f64; 5] = [C::CABIN[0], C::CABIN[1], C::FLOOR, C::FLOOR_HALF, 6.5 * 12.0 * C::IN];

/// What the cabin is asked to take (roster2.md): (name, length, width, height, weight kg, source). **The CH-53D's
/// loading data (the NATOPS's or the -9 manual's) were not found open**: the loads' sizes are their published figures
/// (unverified here), the fit is the cabin's dimensions against them ([`fits`]).
pub const LOADS: [(&str, f64, f64, f64, f64, &str); 3] = [
    ("M151A2 1/4-ton truck, top and windshield down", 3.37, 1.63, 1.35, 1100.0, "published M151A2 figures"),
    ("M151A2 1/4-ton truck, top up", 3.37, 1.63, 1.80, 1100.0, "published M151A2 figures"),
    ("M102 105 mm howitzer, travel position", 5.18, 1.96, 1.59, 1496.0, "published M102 figures"),
];

/// Whether a load of (length, width, height) passes the ramp and stands on the cargo floor ([`CABIN`]), and how many
/// fit end to end in the cabin's 30 ft.
pub fn fits(len: f64, width: f64, height: f64) -> (bool, usize) {
    let ok = width <= 2.0 * CABIN[3] && height <= CABIN[4];
    (ok, if ok { ((CABIN[1] - CABIN[0]) / (len + 0.15)) as usize } else { 0 })
}

// ------------------------------------------------------------------------------------------------ the hull surface

/// The hull: SER's cabin section scaled into each station's (top, bottom, half width), blended towards an ellipse by
/// `round` (the nose and the tail cone): rows `[z, t, b, w, round]` through the loft kit's Fritsch-Carlson tracks.
pub struct Hull {
    tr: Track,
    pub s0: f64,
    pub s1: f64,
    /// the section's points normalised (u = BL / 53, v = (WL - 87) / 104) and their running arc length (0..1)
    pts: Vec<(f64, f64)>,
    arc: Vec<f64>,
}

impl Hull {
    pub fn new(rows: &[[f64; 5]]) -> Hull {
        let keys: Vec<Vec<f64>> = rows.iter().map(|r| r.to_vec()).collect();
        let pts: Vec<(f64, f64)> =
            CABIN_SECTION.iter().map(|&(b, w)| (b / 53.0, (w - 87.0) / (191.0 - 87.0))).collect();
        let mut arc = vec![0.0];
        for i in 1..pts.len() {
            let d = m::hypot(&[pts[i].0 - pts[i - 1].0, pts[i].1 - pts[i - 1].1]);
            arc.push(arc[i - 1] + d);
        }
        let total = arc[arc.len() - 1];
        for a in arc.iter_mut() {
            *a /= total;
        }
        Hull { tr: track(&keys), s0: rows[0][0], s1: rows[rows.len() - 1][0], pts, arc }
    }

    /// The normalised section point at arc fraction `f` (0 the roof's centre, 1 the keel's): a Catmull-Rom curve
    /// through SER's stringers (straight where they are, round over the shoulder and the bilge).
    fn table(&self, f: f64) -> (f64, f64) {
        let n = self.pts.len();
        let mut i = 0;
        while i + 2 < n && self.arc[i + 1] < f {
            i += 1;
        }
        let t = ((f - self.arc[i]) / (self.arc[i + 1] - self.arc[i])).clamp(0.0, 1.0);
        let p = |k: isize| self.pts[k.clamp(0, n as isize - 1) as usize];
        let (p0, p1, p2, p3) = (p(i as isize - 1), p(i as isize), p(i as isize + 1), p(i as isize + 2));
        let cr = |a: f64, b: f64, c: f64, d: f64| {
            let (t2, t3) = (t * t, t * t * t);
            0.5 * (2.0 * b + (-a + c) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (-a + 3.0 * b - 3.0 * c + d) * t3)
        };
        (cr(p0.0, p1.0, p2.0, p3.0).clamp(0.0, 1.0), cr(p0.1, p1.1, p2.1, p3.1).clamp(0.0, 1.0))
    }

    /// The row's parameters at station z: (t, b, w, round).
    pub fn row(&self, z: f64) -> Vec<f64> {
        self.tr.eval(z.clamp(self.s0, self.s1))
    }

    /// The half width at height y at station z (the right side), by bisection on the section.
    pub fn half_width_at(&self, z: f64, y: f64) -> f64 {
        side_x(self, z, y)
    }
}

impl Surface for Hull {
    fn at(&self, s: f64, phi: f64) -> [f64; 3] {
        let p = self.row(s);
        let (t, b, w, round) = (p[0], p[1], m::max(0.0, p[2]), p[3].clamp(0.0, 1.0));
        let ph = ((phi % TAU) + TAU) % TAU;
        let (f, side) = if ph <= PI { (ph / PI, 1.0) } else { ((TAU - ph) / PI, -1.0) };
        let (tu, tv) = self.table(f);
        let a = f * PI;
        let (eu, ev) = (m::sin(a), (1.0 + m::cos(a)) / 2.0);
        let u = tu + (eu - tu) * round;
        let v = tv + (ev - tv) * round;
        [side * w * u, b + (t - b) * v, s]
    }
    fn normal(&self, s: f64, phi: f64) -> [f64; 3] {
        let (e, es) = (1e-3, 2e-3);
        let a = self.at(s, phi - e);
        let b = self.at(s, phi + e);
        let c = self.at(m::max(self.s0, s - es), phi);
        let d = self.at(m::min(self.s1, s + es), phi);
        let p = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let q = [d[0] - c[0], d[1] - c[1], d[2] - c[2]];
        let mut n = [q[1] * p[2] - q[2] * p[1], q[2] * p[0] - q[0] * p[2], q[0] * p[1] - q[1] * p[0]];
        let l = m::hypot3(n[0], n[1], n[2]);
        if l < 1e-10 {
            let sg = if s < (self.s0 + self.s1) / 2.0 { -1.0 } else { 1.0 };
            return [0.0, 0.0, sg];
        }
        for v in n.iter_mut() {
            *v /= l;
        }
        let pt = self.at(s, phi);
        let r = self.row(s);
        let out = [pt[0], pt[1] - (r[0] + r[1]) / 2.0, 0.0];
        if n[0] * out[0] + n[1] * out[1] < 0.0 {
            n = [-n[0], -n[1], -n[2]];
        }
        n
    }
    fn z0(&self) -> f64 {
        self.s0
    }
    fn z1(&self) -> f64 {
        self.s1
    }
}

// ------------------------------------------------------------------------------------------------ the traced shape

/// The trace's samplers (running median 0.08 m; masked samples bridged).
pub struct Trace {
    pub top: Sampler,
    pub bot: Sampler,
    pub hw: Sampler,
}

impl Trace {
    pub fn new() -> Trace {
        Trace {
            top: sampler(&ch53dtrace::side_cols(true), 0.08, None),
            bot: sampler(&ch53dtrace::side_cols(false), 0.08, None),
            hw: sampler(&ch53dtrace::top_cols(), 0.08, None),
        }
    }
    pub fn top(&self, z: f64) -> f64 {
        self.top.at(z).unwrap_or(C::ROOF)
    }
    pub fn bot(&self, z: f64) -> f64 {
        self.bot.at(z).unwrap_or(C::KEEL)
    }
    pub fn hw(&self, z: f64) -> f64 {
        self.hw.at(z).unwrap_or(C::HALF_W)
    }
}

impl Default for Trace {
    fn default() -> Self {
        Trace::new()
    }
}

/// The hull's last station (the tail cone closes into the pylon's trailing edge).
pub const HULL_END: f64 = 12.75;

/// The hull's bottom: the trace's (the nose wheel's well bridged; the cabin on SER's keel; the ramp's and the cargo
/// door's line aft, then the tail cone's end rising into the pylon).
pub fn hull_bottom(tr: &Trace, z: f64) -> f64 {
    if z < C::CABIN[0] {
        let b = if (-5.80..=-4.90).contains(&z) { pl(&[[-5.80, 0.70], [-4.90, 0.53]], z) } else { tr.bot(z) };
        b + (C::KEEL - b) * smooth(z, -5.2, C::CABIN[0])
    } else if z <= C::CABIN[1] {
        C::KEEL
    } else if z < 11.8 {
        m::max(C::KEEL, tr.bot(z)) + (C::KEEL - tr.bot(C::CABIN[1])) * (1.0 - smooth(z, C::CABIN[1], C::CABIN[1] + 0.4))
    } else {
        pl(&[[11.8, 2.32], [12.3, 2.75], [HULL_END, 3.20]], z)
    }
}

/// The hull's top: the cockpit's roof from the trace, SER's roof over the cabin and the tail cone (the drawing's line
/// there is the dorsal fairing's), rising at the end into the pylon.
pub fn hull_top(tr: &Trace, z: f64) -> f64 {
    if z < C::CABIN[0] {
        let t = m::min(tr.top(z), C::ROOF);
        t + (C::ROOF - t) * smooth(z, -4.9, C::CABIN[0])
    } else {
        C::ROOF + pl(&[[11.0, 0.0], [12.0, 0.30], [HULL_END, 0.55]], z)
    }
}

/// The hull's station rows.
pub fn hull_rows(tr: &Trace, zs: &[f64]) -> Vec<[f64; 5]> {
    zs.iter()
        .map(|&z| {
            let tip = z < C::NOSE_Z + 1e-3;
            let end = z > HULL_END - 1e-3;
            let t = hull_top(tr, z);
            let b = m::min(hull_bottom(tr, z), t - 0.05);
            let w = if z < C::CABIN[0] {
                m::min(tr.hw(z), C::HALF_W) + (C::HALF_W - m::min(tr.hw(z), C::HALF_W)) * smooth(z, -4.9, C::CABIN[0])
            } else if z <= C::CABIN[1] {
                C::HALF_W
            } else {
                m::min(tr.hw(m::min(z, 11.9)), C::HALF_W)
            };
            let round = if z < C::CABIN[0] {
                0.45 * (1.0 - smooth(z, -6.1, -4.9))
            } else {
                0.55 * smooth(z, C::CABIN[1], 11.5)
            };
            if tip {
                // the blunt nose closes 1 cm ahead of the traced tip
                [z, 1.60, 1.30, 0.0, round]
            } else if end {
                [z, t, b, 0.0, round]
            } else {
                [z, t, b, w, round]
            }
        })
        .collect()
}

/// The upper fairing over the transmission and between the engines ("doghouse"): its rows `[z, t, b, w, ym, nT, nB,
/// lean, keel]` (ah1tmodel's [`Loft`]); its top the side view's, its half width the front view's (0.66..0.88 m).
pub fn doghouse_rows(tr: &Trace, zs: &[f64]) -> Vec<[f64; 9]> {
    zs.iter()
        .map(|&z| {
            let t = m::max(tr.top(z), C::ROOF + 0.12);
            let w = 0.82 * (0.35 + 0.65 * smooth(z, -4.35, -3.5)) * (1.0 - 0.75 * smooth(z, 2.9, 3.62));
            let w = if z <= -4.299 || z >= 3.649 { 0.0 } else { w };
            [z, t, C::ROOF + 0.005, w, C::ROOF + 0.06, 2.6, 2.0, 0.25, 0.0]
        })
        .collect()
}

/// The tail pylon's leading and trailing edges at height y: the drawing's (side view) remapped so that its tail rotor
/// hub lands on TM-81238's (the drawing's 0.53 m higher: the pylon above the tail cone's roof, y 3.3, is shortened by
/// 0.777 and moved 0.08 m forward at the hub).
pub fn pylon_edges(y: f64) -> (f64, f64) {
    const K: f64 = 0.7766;
    let ys = 3.3 + (y - 3.3) / K;
    let dz = -0.08 * ((ys - 3.3) / 2.39).max(0.0);
    let le = 11.30 + (ys - 3.66) * 0.6757 + dz;
    let te = 12.80 + (ys - 3.92) * 0.6944 + dz;
    (le, te)
}

/// The pylon's top (the tail rotor gearbox's fairing over the hub).
pub const PYLON_TOP: f64 = 5.45;

fn pylon_rows(ys: &[f64]) -> Vec<[f64; 9]> {
    ys.iter()
        .map(|&y| {
            let (le, te) = pylon_edges(y);
            let k = ((y - 2.9) / (PYLON_TOP - 2.9)).clamp(0.0, 1.0);
            let th = 0.22 - 0.08 * k;
            let th = if y >= PYLON_TOP - 1e-6 { 0.0 } else { th };
            [y, te, le, th, le + (te - le) * 0.35, 1.8, 2.2, 0.0, 0.0]
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------ the model

/// What `animate` reads.
#[derive(Clone, Debug, Default)]
pub struct Ch53dLook {
    /// rotor speed over 100 % (0..1)
    pub nr: Option<f64>,
    /// the ramp lowered (0 closed .. 1 on the ground) and the aft cargo door raised (0 .. 1)
    pub ramp: f64,
    pub door: f64,
    /// the anti-collision lights
    pub run: bool,
}

/// `build_ch53d()`'s result: the model and its handles.
pub struct Ch53d {
    pub model: Model,
    pub main: Rotor,
    pub tail: Rotor,
    pub ramp: ObjId,
    pub door: ObjId,
    pub near: ObjId,
    pub far: ObjId,
    pub lods: Vec<LodEntry>,
    pub canvases: Vec<CanvasTex>,
    pub beacon: ObjId,
    pub beacon_on: String,
    pub beacon_off: String,
}

fn smooth_o(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Spec { role: Some(r), detail: DetailSpec::Base }, flat_shading: Some(false), ..Opts::default() }
}
fn role(r: &'static str) -> Opts<'static> {
    Opts { rk: Rk::Role(r), ..Opts::default() }
}

/// The 1980 USMC green (the dated photo; unverified against an FS 595 chip): as the AH-1T's.
const GREEN: u32 = 0x4d5838;

/// A side window or door glass as drawn on the left side (side view): z range, y range.
const WINDOWS: [[f64; 4]; 3] = [[-0.89, -0.44, 1.78, 2.37], [1.51, 1.97, 1.81, 2.39], [3.44, 3.90, 1.81, 2.40]];
/// The cockpit's glazing as drawn (side view, both sides; z range, y range) and how far out from the centre line each
/// pane reaches (|x| range: the side view cannot say; set so the windscreen spans the nose's front, the chin windows
/// sit either side of the nose's middle, the side windows on the sides): the chin windows, the windscreen, the upper
/// windscreen, the side windows, the eyebrow windows over the pilots.
const GLAZING: [[f64; 6]; 5] = [
    [-6.15, -5.32, 1.05, 1.70, 0.32, 0.95],
    [-6.06, -5.09, 1.76, 2.30, 0.04, 1.40],
    [-5.54, -4.88, 2.21, 2.73, 0.04, 1.40],
    [-5.11, -4.21, 1.96, 2.71, 0.95, 2.00],
    [-5.10, -4.34, 2.78, 3.02, 0.30, 1.15],
];

/// Builds the CH-53D.
pub fn build_ch53d() -> Ch53d {
    let tr = Trace::new();
    let mut md = Model::new();
    let g = md.root;
    md.graph[g].name = "ch53d".into();
    let green = m_mat(&mut md, GREEN, &smooth_o("flat"));
    let green_f = m_mat(&mut md, GREEN, &role("flat"));
    let dark = m_mat(&mut md, 0x1d201a, &smooth_o("flat"));
    let black = m_mat(&mut md, 0x141512, &Opts { shininess: Some(6.0), ..role("dark") });
    let metal = m_mat(&mut md, 0x4a4d4f, &Opts { shininess: Some(50.0), ..Opts::default() });
    let blade_m =
        m_mat(&mut md, 0x23251f, &Opts { shininess: Some(25.0), side: Some(Side::Double), ..Opts::default() });
    let green_d = m_mat(&mut md, GREEN, &Opts { side: Some(Side::Double), ..role("flat") });
    let glass_m = glass(&mut md, 0x55686a, 0.50);
    let inner = m_mat(&mut md, 0x55584c, &Opts { side: Some(Side::Back), ..role("flat") });
    let floor_m = m_mat(&mut md, 0x2c2e2a, &role("dark"));
    let seat_m = m_mat(&mut md, 0x6a6a52, &role("fabric"));
    let panel = m_mat(&mut md, 0x1a1b1a, &role("dark"));
    let tyre = m_mat(&mut md, 0x161616, &role("dark"));
    let near = group(&mut md, g, "nearLOD", 0.0, 0.0, 0.0);
    let far = group(&mut md, g, "farLOD", 0.0, 0.0, 0.0);

    // ---- the hull: the nose and cockpit, SER's cabin section FS 162-522, the tail cone to the pylon. The cockpit's
    // glazing, the cabin's windows (dark), the ramp's and the aft door's opening left out (their own meshes).
    let zs = stops(
        &[[C::NOSE_Z, -5.6, 0.03], [-5.6, -4.2, 0.07], [-4.2, 4.6, 0.2], [4.6, 9.0, 0.12], [9.0, HULL_END, 0.1]],
        &[C::NOSE_Z - 0.01, C::CABIN[0], C::CABIN[1], C::RAMP_Z[1], C::RAMP_Z[2], HULL_END],
    );
    let zs: Vec<f64> = std::iter::once(C::NOSE_Z - 0.01).chain(zs.into_iter().filter(|&z| z >= C::NOSE_Z)).collect();
    let hull = Hull::new(&hull_rows(&tr, &zs));
    let ph = phis(64);
    let ramp_w = |z: f64| 0.66 * hull.row(z)[2];
    let mat_of = |i: usize, j: usize| -> i32 {
        let zc = (zs[i] + zs[i + 1]) / 2.0;
        let p = hull.at(zc, (ph[j] + ph[j + 1]) / 2.0);
        let r = hull.row(zc);
        // the ramp's and the aft door's opening: the tail cone's bottom between the channel's sides
        if zc > C::RAMP_Z[0] && zc < C::RAMP_Z[2] && p[1] < r[1] + 0.15 && p[0].abs() < ramp_w(zc) {
            return -1;
        }
        if zc < -4.2 {
            if p[0].abs() < 0.035 && p[1] > 1.0 {
                return 2;
            }
            let ax = p[0].abs();
            if GLAZING.iter().any(|w| zc > w[0] && zc < w[1] && p[1] > w[2] && p[1] < w[3] && ax > w[4] && ax < w[5]) {
                return 1;
            }
        }
        if p[0].abs() > 1.0 {
            let mut wins: Vec<[f64; 4]> = WINDOWS.to_vec();
            if p[0] < 0.0 {
                wins.push([-3.29, -2.88, 1.77, 2.30]);
            } else {
                wins.push([-3.62, -3.22, 1.80, 2.35]);
            }
            if wins.iter().any(|w| zc > w[0] && zc < w[1] && p[1] > w[2] && p[1] < w[3]) {
                return 2;
            }
        }
        0
    };
    k::mesh_multi(&mut md, loft_geo(&hull, &zs, &ph, Some(&mat_of), 0.0), &[&green, &glass_m, &dark], near, "hull");
    // the inside of the skin (cockpit and cabin, to the aft door's end), seen through the glass and the open ramp
    {
        let zl: Vec<f64> = zs.iter().copied().filter(|&z| (-5.9..=C::RAMP_Z[2]).contains(&z)).collect();
        let keep = |i: usize, j: usize| -> i32 {
            let zc = (zl[i] + zl[i + 1]) / 2.0;
            let p = hull.at(zc, (ph[j] + ph[j + 1]) / 2.0);
            let r = hull.row(zc);
            // (open where the ramp is, and behind the cockpit's glazing: the crew look out through it)
            let ax = p[0].abs();
            let glazed = zc < -4.2
                && GLAZING
                    .iter()
                    .any(|w| zc > w[0] && zc < w[1] && p[1] > w[2] && p[1] < w[3] && ax > w[4] && ax < w[5]);
            if glazed || (zc > C::RAMP_Z[0] && p[1] < r[1] + 0.15 && ax < ramp_w(zc)) { -1 } else { 0 }
        };
        k::mesh(&mut md, loft_geo(&hull, &zl, &ph, Some(&keep), -0.03), &inner, near, "interiorLining");
        // the cabin's aft end at FS 689.5 (the tail cone behind it is structure: without it the open ramp showed the
        // sky through the tail cone's single-sided skin)
        let ze = C::RAMP_Z[2] - 0.02;
        let ring: Vec<[f64; 3]> = ph.iter().map(|&p| hull.at(ze, p)).collect();
        let cap = crate::rotarykit::loft(&[ring.clone(), ring], |_, _| -1, 0, -1);
        let wall = inner_solid(&mut md);
        k::mesh(&mut md, cap, &wall, near, "interiorAftBulkhead");
    }

    // ---- the upper fairing (transmission and engine deck), the dorsal fairing over the tail rotor's drive shaft
    let zd = stops(&[[-4.30, -3.4, 0.05], [-3.4, 3.0, 0.15], [3.0, 3.65, 0.05]], &[]);
    let dog = Loft::new(&doghouse_rows(&tr, &zd), Axis::Body);
    let ph32 = phis(32);
    k::mesh(&mut md, loft_geo(&dog, &zd, &ph32, None, 0.0), &green, near, "doghouse");
    let zf = stops(&[[C::SHAFT_FAIRING[0], C::SHAFT_FAIRING[1], 0.25]], &[]);
    let sf_rows: Vec<[f64; 9]> = zf
        .iter()
        .map(|&z| {
            let w = C::SHAFT_FAIRING[3] * smooth(z, C::SHAFT_FAIRING[0], C::SHAFT_FAIRING[0] + 0.3);
            let w = if z >= C::SHAFT_FAIRING[1] - 1e-6 { 0.0 } else { w };
            [z, C::SHAFT_FAIRING[2], C::ROOF + 0.005, w, C::ROOF + 0.03, 2.4, 2.0, 0.1, 0.0]
        })
        .collect();
    let shaft_fairing = Loft::new(&sf_rows, Axis::Body);
    k::mesh(&mut md, loft_geo(&shaft_fairing, &zf, &phis(16), None, 0.0), &green, near, "dorsalFairing");

    // ---- the engine nacelles (T64-GE-413, one each side of the upper fairing): round, the intake's screen ahead
    // (dark), the exhaust aft, a pylon to the roof
    let [e0, e1, ey, er, ex] = C::ENGINE;
    let ze = stops(&[[e0, e1, 0.12]], &[e0 + 0.03, e1 - 0.03]);
    let eng_rows: Vec<[f64; 9]> = ze
        .iter()
        .map(|&z| {
            let r = er * (0.86 + 0.14 * smooth(z, e0, e0 + 0.5)) * (1.0 - 0.18 * smooth(z, e1 - 0.6, e1));
            [z, ey + r, ey - r, r, ey, 2.0, 2.0, 0.0, 0.0]
        })
        .collect();
    let nacelle = Loft::new(&eng_rows, Axis::Body);
    {
        let mut b = Bucket::new();
        for s in [1.0, -1.0] {
            let mut gg = loft_geo(&nacelle, &ze, &ph32, None, 0.0);
            gg.translate(s * ex, 0.0, 0.0);
            k::mesh(&mut md, gg, &green, near, "engine");
            b.add(sph_g(1.0, s * ex, ey, e0 + 0.02, er * 0.82, er * 0.82, 0.04, 16.0, 6.0), &black);
            let mut ex_g = cyl_x(er * 0.62, 0.30, 16.0);
            ex_g.rotate_y(PI / 2.0);
            ex_g.translate(s * (ex + 0.06), ey + 0.02, e1 + 0.10);
            b.add(ex_g, &dark);
            b.add(
                // the fairing under the nacelle down to the roof's shoulder (front view: 1.45..1.8 m out at y 2.5..2.6)
                slab3(
                    &[[e0 + 0.3, 2.45, 0.36], [e1 - 0.3, 2.45, 0.36], [e1 - 0.5, ey, 0.36], [e0 + 0.5, ey, 0.36]],
                    |zz, yy, w| [s * (1.53 + w / 2.0), yy, zz],
                ),
                &green_f,
            );
        }
        b.flush(&mut md, near, "engineParts");
    }

    // ---- the sponsons (the main gear's housings and fuel: side view z -2.68..3.43, front view out to 2.38)
    let [s0, s1, sy0, sy1, sx] = C::SPONSON;
    let zsp = stops(&[[s0, s0 + 0.5, 0.06], [s0 + 0.5, s1 - 0.5, 0.25], [s1 - 0.5, s1, 0.06]], &[]);
    let (zc, half) = ((s0 + s1) / 2.0, (s1 - s0) / 2.0);
    let (yc, hh) = ((sy0 + sy1) / 2.0, (sy1 - sy0) / 2.0);
    // (the inner face at the cabin's wall, 1.30: inside it the sponson would show in the cabin)
    let xc = (sx + 1.30) / 2.0;
    let sp_rows: Vec<[f64; 9]> = zsp
        .iter()
        .map(|&z| {
            let e = m::max(0.0, 1.0 - ((z - zc) / half).powi(2));
            // blunt ahead, drawn out aft (the drawing's sponson: an ellipse in side view, a rounded box in plan)
            let fore = if z < zc { m::pow(e, 0.35) } else { m::pow(e, 0.6) };
            let w = (sx - 1.30) / 2.0 * m::pow(e, 0.25);
            [z, yc + hh * fore, yc - hh * fore, w, yc - 0.1 * hh, 6.0, 6.0, 0.0, 0.0]
        })
        .collect();
    let sponson = Loft::new(&sp_rows, Axis::Body);
    for s in [1.0, -1.0] {
        let mut gg = loft_geo(&sponson, &zsp, &ph32, None, 0.0);
        gg.translate(s * xc, 0.0, 0.0);
        k::mesh(&mut md, gg, &green, near, "sponson");
    }

    // ---- the tail pylon (folds at FS 746; built to TM-81238's tail rotor hub) and the stabilizer on its right
    let yp = stops(&[[2.9, PYLON_TOP, 0.08]], &[]);
    let pylon = Loft::new(&pylon_rows(&yp), Axis::Fin { x: 0.0 });
    k::mesh(&mut md, loft_geo(&pylon, &yp, &ph32, None, 0.0), &green, near, "pylon");
    let stab_y = C::TR_HUB[1] + 0.36;
    let stab_s = stops(&[[0.12, 2.9, 0.15]], &[]);
    let stab = Loft::new(
        &wing_rows(&stab_s, [12.75, 14.05], [13.25, 13.85], [0.09, 0.04]),
        Axis::Wing { y: stab_y, side: 1.0 },
    );
    k::mesh(&mut md, loft_geo(&stab, &stab_s, &phis(16), None, 0.0), &green, near, "stabilizer");

    // ---- the ramp (hinged at the floor, FS 522) and the aft cargo door (hinged aft, FS 689.5), each a slab under the
    // tail cone's channel, its outer face on the hull's bottom line
    let ramp = group(&mut md, near, "ramp", 0.0, C::FLOOR, C::RAMP_Z[0]);
    let door_hinge_y = hull_bottom(&tr, C::RAMP_Z[2]) + 0.12;
    let door = group(&mut md, near, "cargoDoor", 0.0, door_hinge_y, C::RAMP_Z[2]);
    {
        let panel_of = |za: f64, zb: f64, oy: f64, oz: f64, thick: [f64; 2]| -> BufferGeometry {
            let n = 10;
            let mut parts = vec![];
            for i in 0..n {
                let (z0, z1) = (za + (zb - za) * i as f64 / n as f64, za + (zb - za) * (i + 1) as f64 / n as f64);
                let (b0, b1) = (hull_bottom(&tr, z0), hull_bottom(&tr, z1));
                let k0 = i as f64 / n as f64;
                let k1 = (i + 1) as f64 / n as f64;
                let (t0, t1) = (thick[0] + (thick[1] - thick[0]) * k0, thick[0] + (thick[1] - thick[0]) * k1);
                let (w0, w1) = (ramp_w(z0), ramp_w(z1));
                // a box section per strip: the outer face on the bottom line, the inner face `t` above it
                let mut gseg = hexa(
                    [[-w0, b0, z0], [w0, b0, z0], [w0, b0 + t0, z0], [-w0, b0 + t0, z0]],
                    [[-w1, b1, z1], [w1, b1, z1], [w1, b1 + t1, z1], [-w1, b1 + t1, z1]],
                );
                gseg.translate(0.0, -oy, -oz);
                parts.push(gseg);
            }
            crate::rotarykit::merge(&mut parts)
        };
        let rg = panel_of(C::RAMP_Z[0], C::RAMP_Z[1], C::FLOOR, C::RAMP_Z[0], [C::FLOOR - C::KEEL, 0.14]);
        k::mesh(&mut md, rg, &green_d, ramp, "rampPanel");
        let dg = panel_of(C::RAMP_Z[1], C::RAMP_Z[2], door_hinge_y, C::RAMP_Z[2], [0.12, 0.12]);
        k::mesh(&mut md, dg, &green_d, door, "doorPanel");
    }

    // ---- the cabin: the cargo floor, the bulkheads, the troop seats (as stations() publishes them)
    {
        let mut b = Bucket::new();
        let fw = C::HALF_W - 0.06;
        b.add(
            slab3(
                &[[C::CABIN[0], -fw, 0.04], [C::CABIN[1], -fw, 0.04], [C::CABIN[1], fw, 0.04], [C::CABIN[0], fw, 0.04]],
                |zz, xx, w| [xx, C::FLOOR - w / 2.0, zz],
            ),
            &floor_m,
        );
        // the cockpit's floor (FS 100-162) and the bulkhead's frame at FS 162 (a doorway between the pilots' seats)
        b.add(
            slab3(
                &[[-5.75, -1.1, 0.04], [C::CABIN[0], -1.2, 0.04], [C::CABIN[0], 1.2, 0.04], [-5.75, 1.1, 0.04]],
                |zz, xx, w| [xx, C::FLOOR + 0.10 - w / 2.0, zz],
            ),
            &floor_m,
        );
        for s in [1.0, -1.0] {
            b.add(
                slab3(
                    &[
                        [0.45, C::FLOOR, 0.05],
                        [1.30, C::FLOOR, 0.05],
                        [1.30, C::ROOF - 0.05, 0.05],
                        [0.45, C::ROOF - 0.05, 0.05],
                    ],
                    |xx, yy, w| [s * xx, yy, C::CABIN[0] + w / 2.0],
                ),
                &inner_solid(&mut md),
            );
        }
        b.flush(&mut md, near, "interiorStructure");
        let mut sb = Bucket::new();
        for st in stations().iter().filter(|s| s.name.starts_with("troop")) {
            let [x, y, z] = st.pos;
            let sg = x.signum();
            sb.add(
                slab3(
                    &[
                        [z - 0.21, x - sg * 0.02, 0.04],
                        [z + 0.21, x - sg * 0.02, 0.04],
                        [z + 0.21, x - sg * 0.42, 0.04],
                        [z - 0.21, x - sg * 0.42, 0.04],
                    ],
                    |zz, xx, w| [xx, y - w / 2.0, zz],
                ),
                &seat_m,
            );
            sb.add(
                slab3(
                    &[
                        [z - 0.21, y + 0.05, 0.03],
                        [z + 0.21, y + 0.05, 0.03],
                        [z + 0.21, y + 0.62, 0.03],
                        [z - 0.21, y + 0.62, 0.03],
                    ],
                    |zz, yy, w| [x + sg * 0.06 + w / 2.0, yy, zz],
                ),
                &seat_m,
            );
        }
        sb.flush(&mut md, near, "troopSeats");
    }

    // ---- the cockpit: two pilots' seats, the instrument panel under its glare shield, the centre console (outlines:
    // the NATOPS's cockpit figures were not found open)
    {
        let mut b = Bucket::new();
        for st in stations().iter().take(2) {
            let [x, y, z] = st.pos;
            b.add(
                slab3(
                    &[
                        [z - 0.25, x - 0.25, 0.10],
                        [z + 0.25, x - 0.25, 0.10],
                        [z + 0.25, x + 0.25, 0.10],
                        [z - 0.25, x + 0.25, 0.10],
                    ],
                    |zz, xx, w| [xx, y - w / 2.0, zz],
                ),
                &seat_m,
            );
            b.add(
                slab3(
                    &[[y, x - 0.25, 0.10], [y + 0.85, x - 0.24, 0.10], [y + 0.85, x + 0.24, 0.10], [y, x + 0.25, 0.10]],
                    |yy, xx, w| [xx, yy, z + 0.26 + w / 2.0],
                ),
                &seat_m,
            );
        }
        let pz = PILOT_EYE[2] - 0.80;
        b.add(
            slab3(
                &[
                    [-1.05, PILOT_EYE[1] - 0.80, 0.06],
                    [1.05, PILOT_EYE[1] - 0.80, 0.06],
                    [1.05, PILOT_EYE[1] - 0.24, 0.06],
                    [-1.05, PILOT_EYE[1] - 0.24, 0.06],
                ],
                |xx, yy, w| [xx, yy, pz + w / 2.0],
            ),
            &panel,
        );
        b.add(
            slab3(
                &[[-1.08, pz - 0.05, 0.03], [1.08, pz - 0.05, 0.03], [1.08, pz + 0.18, 0.03], [-1.08, pz + 0.18, 0.03]],
                |xx, zz, w| [xx, PILOT_EYE[1] - 0.22 + w / 2.0, zz],
            ),
            &panel,
        );
        b.add(
            slab3(
                &[
                    [pz, -0.18, 0.40],
                    [PILOT_EYE[2] + 0.30, -0.18, 0.40],
                    [PILOT_EYE[2] + 0.30, 0.18, 0.40],
                    [pz, 0.18, 0.40],
                ],
                |zz, xx, w| [xx, PILOT_EYE[1] - 1.05 + w / 2.0, zz],
            ),
            &panel,
        );
        for s in [1.0, -1.0] {
            b.add(
                round_tube(
                    &[
                        [s * PILOT_EYE[0], PILOT_EYE[1] - 0.95, PILOT_EYE[2] - 0.40],
                        [s * PILOT_EYE[0], PILOT_EYE[1] - 0.60, PILOT_EYE[2] - 0.45],
                    ],
                    0.02,
                    4,
                    6,
                ),
                &black,
            );
        }
        b.flush(&mut md, near, "cockpit");
    }

    // ---- the landing gear: twin nose wheels, twin main wheels under each sponson, the struts; the tail bumper
    {
        let mut b = Bucket::new();
        let wheel = |x: f64, z: f64, w: f64| {
            let mut gw = cyl_x(C::WHEEL_R, w, 18.0);
            gw.translate(x, C::WHEEL_R, z);
            gw
        };
        for s in [1.0, -1.0] {
            b.add(wheel(s * C::NOSE_WHEEL[0], C::NOSE_WHEEL[1], 0.20), &tyre);
            for &x in &C::MAIN_WHEEL[..2] {
                b.add(wheel(s * x, C::MAIN_WHEEL[2], 0.26), &tyre);
            }
            let mx = (C::MAIN_WHEEL[0] + C::MAIN_WHEEL[1]) / 2.0;
            b.add(
                round_tube(
                    &[
                        [s * mx, C::WHEEL_R, C::MAIN_WHEEL[2]],
                        [s * mx, 0.75, C::MAIN_WHEEL[2] + 0.05],
                        [s * mx, 1.0, C::MAIN_WHEEL[2] + 0.1],
                    ],
                    0.07,
                    4,
                    8,
                ),
                &metal,
            );
            let mut ax = cyl_x(0.05, C::MAIN_WHEEL[1] - C::MAIN_WHEEL[0], 8.0);
            ax.translate(s * mx, C::WHEEL_R, C::MAIN_WHEEL[2]);
            b.add(ax, &metal);
        }
        b.add(
            round_tube(
                &[
                    [0.0, C::WHEEL_R, C::NOSE_WHEEL[1]],
                    [0.0, 0.62, C::NOSE_WHEEL[1] + 0.05],
                    [0.0, 0.85, C::NOSE_WHEEL[1] + 0.12],
                ],
                0.06,
                4,
                8,
            ),
            &metal,
        );
        let mut ax = cyl_x(0.04, 2.0 * C::NOSE_WHEEL[0], 8.0);
        ax.translate(0.0, C::WHEEL_R, C::NOSE_WHEEL[1]);
        b.add(ax, &metal);
        b.add(round_tube(&[[0.0, 2.45, 11.70], [0.0, 2.15, 12.05], [0.0, 1.92, 12.40]], 0.05, 6, 6), &metal);
        b.add(sph_g(1.0, 0.0, 1.92, 12.42, 0.10, 0.05, 0.16, 8.0, 4.0), &black);
        b.flush(&mut md, near, "gear");
    }

    // ---- the main rotor: the tilted mast, the swashplate, the six-armed articulated hub, the blades, the disc
    // (the mast's frame at the hub, tilted about it: the hub stays on FS 336.4)
    let mast = group(&mut md, near, "mast", C::HUB[0], C::HUB[1], C::HUB[2]);
    rot(&mut md, mast, |e| e.x = -C::SHAFT_TILT);
    let mast_foot = 4.20 - C::HUB[1];
    {
        let mut b = Bucket::new();
        let h = -mast_foot;
        let mut sh = cyl_y(0.16, 0.14, h, 14.0, false);
        sh.translate(0.0, mast_foot + h / 2.0, 0.0);
        b.add(sh, &metal);
        let mut sw = cyl_y(0.62, 0.62, 0.10, 20.0, false);
        sw.translate(0.0, -0.42, 0.0);
        b.add(sw, &metal);
        b.flush(&mut md, mast, "mastParts");
    }
    let spin = group(&mut md, mast, "rotorHub", 0.0, 0.0, 0.0);
    {
        let mut b = Bucket::new();
        let mut plate = cyl_y(0.55, 0.50, 0.30, 24.0, false);
        plate.translate(0.0, 0.0, 0.0);
        b.add(plate, &metal);
        b.add(sph_g(1.0, 0.0, 0.17, 0.0, 0.45, 0.14, 0.45, 16.0, 6.0), &metal);
        for i in 0..C::BLADES {
            let a = i as f64 * TAU / C::BLADES as f64;
            let mut arm = cyl_x(0.11, 1.10, 10.0);
            arm.translate(0.95, 0.0, 0.0);
            arm.rotate_y(a);
            b.add(arm, &metal);
            let mut dmp = cyl_x(0.06, 0.70, 8.0);
            dmp.translate(0.85, 0.12, 0.20);
            dmp.rotate_y(a);
            b.add(dmp, &dark);
        }
        b.flush(&mut md, spin, "hubParts");
    }
    {
        let c = C::CHORD;
        let mut parts = vec![];
        for i in 0..C::BLADES {
            let a = i as f64 * TAU / C::BLADES as f64;
            let n = 8;
            for sgm in 0..n {
                let (r0, r1) =
                    (1.45 + (C::R - 1.45) * sgm as f64 / n as f64, 1.45 + (C::R - 1.45) * (sgm + 1) as f64 / n as f64);
                let th = |r: f64| C::TWIST * (r - 0.75 * C::R) / C::R + 0.10;
                let (t0, t1) = (th(r0), th(r1));
                let pt = |r: f64, bb: f64, w: f64, t: f64| {
                    [r, w * m::cos(t) - bb * m::sin(t), bb * m::cos(t) + w * m::sin(t)]
                };
                let (h0, h1) = (0.035, 0.03);
                let mut gb = hexa(
                    [
                        pt(r0, -0.25 * c, -h0, t0),
                        pt(r0, 0.75 * c, -h0 * 0.3, t0),
                        pt(r0, 0.75 * c, h0 * 0.3, t0),
                        pt(r0, -0.25 * c, h0, t0),
                    ],
                    [
                        pt(r1, -0.25 * c, -h1, t1),
                        pt(r1, 0.75 * c, -h1 * 0.3, t1),
                        pt(r1, 0.75 * c, h1 * 0.3, t1),
                        pt(r1, -0.25 * c, h1, t1),
                    ],
                );
                gb.rotate_y(a);
                parts.push(gb);
            }
            let mut cuff = cyl_x(0.10, 0.45, 10.0);
            cuff.translate(1.25, 0.0, 0.0);
            cuff.rotate_y(a);
            parts.push(cuff);
        }
        k::mesh(&mut md, crate::rotarykit::merge(&mut parts), &blade_m, spin, "blade");
    }
    let disc = group(&mut md, mast, "rotorDisc", 0.0, 0.0, 0.0);
    let disc_m = b_mat(&mut md, 0x181a17, BOpts::disc(0.0));
    {
        let d = k::mesh(&mut md, ring_geo(1.2, C::R, 72), &disc_m, disc, "disc");
        md.scene.meshes.get_mut(&d).unwrap().render_order = 2.0;
        md.graph[disc].scale.y = 0.02;
    }
    let main = Rotor { spin, disc, disc_m, psi: 0.3 };

    // ---- the tail rotor (four blades, on the pylon's left, its axis along x) and its gearbox's fairing
    {
        let mut b = Bucket::new();
        let (le, te) = pylon_edges(C::TR_HUB[1]);
        b.add(
            sph_g(1.0, -0.05, C::TR_HUB[1], (le + te) / 2.0 + 0.1, 0.24, 0.30, (te - le) / 2.0 + 0.05, 14.0, 8.0),
            &green_f,
        );
        let mut sh = cyl_x(0.07, 0.75, 8.0);
        sh.translate(C::TR_HUB[0] / 2.0, C::TR_HUB[1], C::TR_HUB[2]);
        b.add(sh, &metal);
        b.flush(&mut md, near, "trGearbox");
    }
    let tr_spin = group(&mut md, near, "tailRotorHub", C::TR_HUB[0], C::TR_HUB[1], C::TR_HUB[2]);
    {
        let c = C::TR_CHORD;
        let mut parts = vec![];
        for i in 0..4 {
            let a = i as f64 * TAU / 4.0;
            let mut bl = slab3(
                &[
                    [0.25, -0.25 * c, 0.05],
                    [C::TR_R, -0.25 * c, 0.03],
                    [C::TR_R, 0.75 * c, 0.01],
                    [0.25, 0.75 * c, 0.015],
                ],
                |aa, bb, w| [w, aa, -bb],
            );
            bl.rotate_x(a);
            parts.push(bl);
        }
        let mut hub = cyl_x(0.16, 0.22, 12.0);
        hub.translate(0.0, 0.0, 0.0);
        parts.push(hub);
        k::mesh(&mut md, crate::rotarykit::merge(&mut parts), &blade_m, tr_spin, "tailRotorBlade");
    }
    let tr_disc = group(&mut md, near, "tailRotorDisc", C::TR_HUB[0], C::TR_HUB[1], C::TR_HUB[2]);
    let tr_disc_m = b_mat(&mut md, 0x181a17, BOpts::disc(0.0));
    {
        let d = k::mesh(&mut md, ring_geo(0.25, C::TR_R, 40), &tr_disc_m, tr_disc, "trDisc");
        md.scene.meshes.get_mut(&d).unwrap().render_order = 2.0;
        rot(&mut md, tr_disc, |e| e.z = -PI / 2.0);
        md.graph[tr_disc].scale.y = 0.01;
    }
    let tail = Rotor { spin: tr_spin, disc: tr_disc, disc_m: tr_disc_m, psi: 0.0 };

    // ---- the blade antenna on the dorsal fairing (drawn z 7.39..7.67), the anti-collision beacon on the fairing's aft
    // end, the position lights on the sponsons' tips (red left)
    {
        let mut b = Bucket::new();
        b.add(
            slab3(&[[7.39, 3.31, 0.03], [7.67, 3.31, 0.03], [7.62, 3.63, 0.02], [7.49, 3.63, 0.02]], |zz, yy, w| {
                [w / 2.0 - 0.0, yy, zz]
            }),
            &black,
        );
        b.flush(&mut md, near, "antenna");
    }
    let beacon_off = m_mat(&mut md, 0x3a1210, &role("lamp"));
    let beacon_on = b_mat(&mut md, 0xff3a24, BOpts::default());
    let beacon = k::mesh(&mut md, sph_g(0.08, 0.0, 3.36, 3.40, 1.0, 0.8, 1.0, 8.0, 6.0), &beacon_off, near, "beacon");
    {
        let red = m_mat(&mut md, 0x8a1a14, &role("lamp"));
        let grn = m_mat(&mut md, 0x1a6a2a, &role("lamp"));
        let y = (C::SPONSON[2] + C::SPONSON[3]) / 2.0;
        k::mesh(&mut md, sph_g(0.05, C::SPONSON[4] - 0.02, y, -1.0, 1.0, 1.0, 1.0, 6.0, 4.0), &grn, near, "navRight");
        k::mesh(&mut md, sph_g(0.05, -C::SPONSON[4] + 0.02, y, -1.0, 1.0, 1.0, 1.0, 6.0, 4.0), &red, near, "navLeft");
    }

    // ---- markings: MARINES on the aft cabin over the ramp's hinge with the modex 24 ahead of it (the 1980 photo of
    // 157173; the PD 1981 photo of an HMH-361 D puts MARINES at the same place), the national insignia, subdued, on the
    // sponsons (the 1981 photo), CJ on the pylon, CH-53D / 157173 on the tail cone (the 1980 photo)
    let canvases = vec![
        canvas("ch53dMarines", 512, 96, "MARINES, black stencil"),
        canvas("ch53dNum", 128, 96, "24, black"),
        canvas("ch53dCode", 192, 128, "CJ, black"),
        canvas("ch53dBuno", 256, 96, "CH-53D over 157173, black"),
        canvas("ch53dInsig", 256, 128, "the national insignia, subdued (meshkit.js drawStarBar lowvis)"),
    ];
    for s in [1.0, -1.0] {
        let x = |z: f64, y: f64, half: f64| m::max(side_x(&hull, z - half, y), side_x(&hull, z + half, y)) + 0.012;
        let d = decal(&mut md, "ch53dMarines", 2.40, 0.45);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * x(5.40, 2.40, 1.2), 2.40, 5.40, 0.0);
        let d = decal(&mut md, "ch53dNum", 0.62, 0.46);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * x(2.70, 2.10, 0.3), 2.10, 2.70, 0.0);
        let d = decal(&mut md, "ch53dInsig", 1.10, 0.55);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * (C::SPONSON[4] + 0.015), 1.12, 1.0, 0.0);
        let d = decal(&mut md, "ch53dBuno", 0.90, 0.34);
        name_decal(&mut md, d);
        side_decal(&mut md, near, d, s, s * x(9.4, 2.75, 0.45), 2.75, 9.4, 0.0);
        let yc = 4.15;
        let (le, te) = pylon_edges(yc);
        let d = decal(&mut md, "ch53dCode", 0.80, 0.55);
        name_decal(&mut md, d);
        side_decal(
            &mut md,
            near,
            d,
            s,
            s * (0.22 - 0.08 * (yc - 2.9) / (PYLON_TOP - 2.9) + 0.012),
            yc,
            (le + te) / 2.0,
            0.0,
        );
    }

    // ---- the far level: the hull, the upper fairing, the sponsons, the nacelles, the pylon: coarse, one draw
    {
        let zc = stops(&[[C::NOSE_Z, -4.4, 0.25], [-4.4, HULL_END, 0.6]], &[C::CABIN[0], C::CABIN[1], HULL_END]);
        let zc: Vec<f64> =
            std::iter::once(C::NOSE_Z - 0.01).chain(zc.into_iter().filter(|&z| z >= C::NOSE_Z)).collect();
        let hc = Hull::new(&hull_rows(&tr, &zc));
        let p12 = phis(14);
        let mut parts = vec![
            loft_geo(&hc, &zc, &p12, None, 0.0),
            loft_geo(&dog, &zd, &phis(10), None, 0.0),
            loft_geo(&pylon, &yp, &phis(8), None, 0.0),
        ];
        for s in [1.0, -1.0] {
            let mut gs = loft_geo(&sponson, &zsp, &phis(10), None, 0.0);
            gs.translate(s * xc, 0.0, 0.0);
            parts.push(gs);
            let mut ge = loft_geo(&nacelle, &ze, &phis(10), None, 0.0);
            ge.translate(s * ex, 0.0, 0.0);
            parts.push(ge);
        }
        k::mesh(&mut md, crate::rotarykit::merge(&mut parts), &green_f, far, "farBody");
    }
    let mut lods = Vec::new();
    for ob in md.graph.subtree(near) {
        if md.scene.meshes.contains_key(&ob) {
            lods.extend(lod::detail(&mut md, ob, C::FAR_AT, 0.0));
        }
    }
    lods.push(lod::create_lod(&mut md, g, &[(near, Some(C::FAR_AT)), (far, None)]));

    let mut a = Ch53d { model: md, main, tail, ramp, door, near, far, lods, canvases, beacon, beacon_on, beacon_off };
    a.animate(&Ch53dLook::default(), 0.0, 0.0);
    a
}

/// A closed box between two quadrilaterals (each corner listed in the same order round both): the loft kit's
/// skin through the two rings and a fan over each end (double-sided materials draw it).
fn hexa(a: [[f64; 3]; 4], b: [[f64; 3]; 4]) -> BufferGeometry {
    let ring = |q: [[f64; 3]; 4]| vec![q[0], q[1], q[2], q[3], q[0]];
    crate::rotarykit::loft(&[ring(a), ring(b)], |_, _| 0, 0, 0)
}

/// The bulkhead's material (the cabin's lining colour, both sides).
fn inner_solid(md: &mut Model) -> String {
    m_mat(md, 0x55584c, &Opts { side: Some(Side::Double), ..role("flat") })
}

impl Ch53d {
    /// Poses the rotors, the ramp and the aft door, the lights.
    pub fn animate(&mut self, s: &Ch53dLook, dt: f64, time: f64) {
        let md = &mut self.model;
        let nr = s.nr.unwrap_or(0.0);
        self.main.psi = (self.main.psi + nr * C::OMEGA * dt) % TAU;
        let psi = self.main.psi;
        rot(md, self.main.spin, |e| e.y = psi);
        self.tail.psi = (self.tail.psi + nr * C::TR_OMEGA * dt) % TAU;
        let tpsi = self.tail.psi;
        rot(md, self.tail.spin, |e| e.x = tpsi);
        let dk = smooth(nr, 0.35, 0.9);
        for r in [&self.main, &self.tail] {
            lod::set_base(md, &r.disc_m, |mm| mm.opacity = 0.15 * dk);
            md.graph[r.disc].visible = dk > 0.01;
        }
        let ramp = s.ramp.clamp(0.0, 1.0) * C::RAMP_OPEN;
        rot(md, self.ramp, |e| e.x = ramp);
        let door = s.door.clamp(0.0, 1.0) * C::DOOR_OPEN;
        rot(md, self.door, |e| e.x = door);
        let fl = (s.run || nr > 0.05) && (time % 1.1) < 0.1;
        md.scene.meshes.get_mut(&self.beacon).unwrap().material =
            if fl { self.beacon_on.clone() } else { self.beacon_off.clone() };
    }

    /// The canvas textures the decals name, in creation order.
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.key.clone()).collect()
    }

    /// The named decal drawn (native: no JS source). `None` for a name the CH-53D has not.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let cv = self.canvases.iter().find(|c| c.key == name)?;
        let (w, h) = (cv.width as f64, cv.height as f64);
        let mut x = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        x.clear_rect(0.0, 0.0, w, h);
        let text = |x: &mut Ctx2d, t: &str, px: f64, cy: f64| {
            x.set_font(&format!("bold {px}px \"Arial Narrow\", Arial, sans-serif"));
            x.set_text_align("center");
            x.set_text_baseline("middle");
            x.set_fill_style("#121410");
            x.fill_text(t, w / 2.0, cy);
        };
        match name {
            "ch53dMarines" => text(&mut x, "MARINES", 84.0, h / 2.0 + 2.0),
            "ch53dNum" => text(&mut x, "24", 84.0, h / 2.0 + 2.0),
            "ch53dCode" => text(&mut x, "CJ", 112.0, h / 2.0 + 4.0),
            "ch53dInsig" => k::draw_star_bar(&mut x, w, h, true),
            "ch53dBuno" => {
                text(&mut x, "CH-53D", 34.0, h * 0.28);
                text(&mut x, "157173", 40.0, h * 0.72);
            }
            _ => return None,
        }
        Some(x.into_tape())
    }

    /// The crew's eye points in the model frame (pilot, copilot, crew chief).
    pub fn eyes(&self) -> Vec<Vector3> {
        stations().iter().filter_map(|s| s.eye.map(|e| Vector3::new(e[0], e[1], e[2]))).collect()
    }
}
