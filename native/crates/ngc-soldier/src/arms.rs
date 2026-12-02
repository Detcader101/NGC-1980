//! **arms1** (brief `docs/ngc1980/native-briefs/arms1.md`; findings `docs/ngc1980/findings/native-arms.md`): the
//! weapons this crate defines itself because the old crate's data does not have them, and the telescope as data.
//!
//! - [`M21`]: the US Army's M21 sniper rifle (an accurized M14 National Match rifle), semi-automatic, 20 rounds, the
//!   7.62 mm M80 ball of `ngc-infantry`'s ballistics (the M60's round), in the weapons data's own shape
//!   ([`m21_definition`]) so that [`crate::gun::Profile`] reads it as it reads the others, and `ngc-infantry`'s
//!   public calls (`weapons::recoil_impulse`, `ballistics::zero_angle`) work on it unchanged.
//! - [`Telescope`]: the Adjustable Ranging Telescope II: 3-9x, second focal plane, the ranging reticle, the ballistic
//!   cam (300-900 m), the eye box. The program's lens shader (`scope.wgsl`) computes the same eye box per pixel;
//!   [`Telescope::eye_box`] is its reference (and what an AI or the arena's feed can ask: ARENA.md F3).
//!
//! Every number carries its source; "est." marks an estimate with its reason. The asset's own numbers (sockets, parts'
//! travel) are in `native/assets/arms/arms.json`, written by `native/tools/arms/export.py`.

use crate::gun::{Curve, Profile};
use ngc_infantry::ballistics as b;
use serde_json::{Value, json};
use std::f64::consts::PI;
use std::sync::LazyLock;

const IN: f64 = 0.0254;
const LB: f64 = 0.453_592_37;
const MOA: f64 = PI / 10800.0;

/// The weapon key the soldier is given (`Soldier::new(pos, yaw, M21, seed)`).
pub const M21: &str = "M21";

/// The M21's numbers, each with its source.
pub mod m21 {
    use super::{IN, LB};
    /// "Weight w/equipment 9.1 lb" (TM 9-1005-223-10 1-6a: the M14) + the ART II and its mount (est. 1.0 kg: a
    /// commercial 3-9x40 of the time ~0.45 kg, the aluminium mount with its cam ~0.55 kg).
    pub const MASS: f64 = 9.1 * LB + 1.0;
    /// "Length w/flash suppressor 44.3 in" (TM -10 1-6a).
    pub const LENGTH: f64 = 44.3 * IN;
    /// "Length of barrel 22 in" (TM -10 1-6a).
    pub const BARREL: f64 = 22.0 * IN;
    /// "Magazine cartridge capacity 20 rd" (TM -10 1-6a).
    pub const CAP: u32 = 20;
    /// The M14's cyclic rate, 750 rpm (TM -10 1-6a): the M21 has no selector (semi-automatic only, FM 23-10 B-1), so
    /// this is the action's own cycle (80 ms), shorter than the finger ([`crate::data::SEMI_MIN`]).
    pub const CYCLIC_RPM: f64 = 750.0;
    /// Time to the iron sights (s): est. between the M16A1's 0.32 s and the M60's 0.50 s (SOLDIER.md "Aim") for a
    /// 4.1 kg rifle without the telescope.
    pub const ADS_IRONS: f64 = 0.42;
    /// Time to the telescope (s): est.: the head has to find the eye box (12 mm at 3x, 4 mm at 9x across) as well as
    /// raise the rifle; a "slow" precision curve (precision late, Siege Y9S1) as the M60's.
    pub const ADS_SCOPE: f64 = 0.55;
    /// The muzzle's rise per N·s of impulse (rad/s per N·s, the data's `rise`): est. 0.06, about the M16A1's 0.055:
    /// the M14 stock's drop (the bore ~100 mm above the butt's centre, against ~35 mm on the M16A1's straight stock)
    /// raises the turning moment, the 5.1 kg rifle with its telescope (against 3.3 kg) the inertia; the two near
    /// cancel, so the kick is the round's larger impulse (11.9 against 5.8 N·s).
    pub const RISE: f64 = 0.06;
    pub const RISE_YAW: f64 = 0.015;
    /// The iron sights' line above the bore (m): the trace (the aperture's centre at +29 mm; `arms.json`
    /// `rear_sight`), graduated in metres 100-1100 by 100 (TM -10 2-2e: "the pinion, which is calibrated in meters").
    pub const IRON_HEIGHT: f64 = 0.029;
    pub const IRON_RANGES: [f64; 3] = [100.0, 1100.0, 100.0];
    /// The telescope's axis above the bore (m): est. (the asset: 64 mm; `arms.json` `scope_axis_rear`).
    pub const SCOPE_HEIGHT: f64 = 0.064;
}

/// The M21 as the weapons data's JSON shape (`ngc-infantry` weapons.data.json): what [`crate::gun::Profile`] and the
/// old crate's public calls read. The round is the M60's M80 ball (same cartridge; the M21's match round M118 is
/// not in the ballistics data: Improvements). Reloads: the M16A1's keys with the M14's magazine rocked in front first
/// (est. +0.2 s each).
pub fn m21_definition() -> &'static Value {
    static DEF: LazyLock<Value> = LazyLock::new(|| {
        json!({
            "key": M21, "name": "M21", "cls": "rifle", "feed": "mag", "fit": "M14-20", "round": "M80",
            "mass": m21::MASS, "length": m21::LENGTH, "barrel": m21::BARREL, "rpm": 0,
            "modes": ["safe", "semi"], "closedBolt": true, "holdOpen": true,
            "sight": {"kind": "aperture", "radius": 0.666, "height": m21::IRON_HEIGHT,
                      "ranges": m21::IRON_RANGES},
            // the M80 cartridge's charge (2.98 g) and gas velocity as the M60's: the same round
            "disp": 0.6, "gasV": 1250, "charge": 0.00298, "rise": m21::RISE, "riseYaw": m21::RISE_YAW,
            "ads": m21::ADS_IRONS,
            "actions": {
                "speed": {"dur": 2.6, "keys": [[0.1, "magRelease"], [0.2, "dropMag"], [0.35, "reach"], [0.55, "draw"], [0.78, "magIn"], [0.9, "chargeFwd"]]},
                "tactical": {"dur": 4.4, "keys": [[0.08, "magRelease"], [0.25, "reach"], [0.42, "stowMag"], [0.6, "draw"], [0.82, "magIn"], [0.93, "chargeFwd"]]},
                "charge": {"dur": 1.0, "keys": [[0.25, "chargeBack"], [0.6, "chargeFwd"]]}
            }
        })
    });
    &DEF
}

/// The M21's [`Profile`] (what `Profile::of("M21")` returns: gun.rs's marked block calls this).
pub fn profile(key: &str) -> Option<Profile> {
    if key != M21 {
        return None;
    }
    let mut p = Profile::from_definition(M21, m21_definition(), m21::CAP)?;
    p.ads_time = m21::ADS_IRONS;
    p.curve = Curve::Linear;
    Some(p)
}

/// The 7.62 mm M80 ball the M21 fires (the ballistics data's round: through its public call).
pub fn round() -> &'static b::Round {
    b::round("M80")
}

/// The free recoil impulse of one round (N·s): `ngc_infantry::weapons::recoil_impulse` on the definition.
pub fn recoil_impulse() -> f64 {
    ngc_infantry::weapons::recoil_impulse(m21_definition(), None)
}

/// A reticle's pattern, as subtensions at the range its power is set for ([`Telescope::range_for_power`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reticle {
    /// ART II (FM 23-10 B-8a(4), TC 23-14 fig. 2-17): a crosshair; two dots on the horizontal line 30 in either side
    /// of the vertical; a short vertical stadia that spans 1 m at the range; three thick aiming posts (left, right,
    /// bottom: the figure's, not to scale, their tips at 0.45 and 0.52 of the field's radius).
    Art2,
    /// ART I (B-8a(4), fig. 2-16): a crosshair; stadia 15 in above and below the horizontal and 30 in left and right
    /// of the vertical.
    Art1,
}

/// The Adjustable Ranging Telescope II.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Telescope {
    /// Magnification, low and high (TC 23-14 2-3a: "3 to 9 variable power").
    pub power: [f64; 2],
    /// True field of view (full angle, rad) at the low and high power: est. 34 and 13 ft at 100 yd (the period's
    /// commercial 3-9x40; no manual figure found).
    pub fov: [f64; 2],
    /// The objective's clear aperture (m): est. 40 mm.
    pub objective: f64,
    /// Eye relief (m): est. 3.3 in.
    pub eye_relief: f64,
    /// The eye's pupil by day (m): 3 mm across.
    pub eye_pupil: f64,
    /// One click (rad): 0.5 MOA (TC 23-14 2-3b(3)).
    pub click: f64,
    /// The zero (m) and the cam's span (m): 300; 300-900 (TC 23-14 2-3d, 2-3e).
    pub zero: f64,
    pub cam: [f64; 2],
    /// The axis above the bore (m) and the eyepiece's clear radius (m): the asset.
    pub height: f64,
    pub eyepiece_r: f64,
    pub reticle: Reticle,
}

/// The ART II as fielded on the M21.
pub const ART2: Telescope = Telescope {
    power: [3.0, 9.0],
    fov: [0.113_252, 0.043_327],
    objective: 0.040,
    eye_relief: 3.3 * IN,
    eye_pupil: 0.003,
    click: 0.5 * MOA,
    zero: 300.0,
    cam: [300.0, 900.0],
    height: m21::SCOPE_HEIGHT,
    eyepiece_r: 0.015,
    reticle: Reticle::Art2,
};

impl Telescope {
    /// The true field of view (full angle, rad) at power `p`: the apparent field (the eyepiece's, `2 atan(M tan(θ/2))`)
    /// interpolated in power between the two ends, divided back by the power.
    pub fn fov_at(&self, p: f64) -> f64 {
        let p = p.clamp(self.power[0], self.power[1]);
        let app = |i: usize| (self.power[i] * (self.fov[i] * 0.5).tan()).atan();
        let k = (p - self.power[0]) / (self.power[1] - self.power[0]);
        let a = app(0) + (app(1) - app(0)) * k;
        2.0 * (a.tan() / p).atan()
    }
    /// The apparent field's half angle (rad) at power `p`: the bright disc's radius as the eye sees it.
    pub fn apparent_half(&self, p: f64) -> f64 {
        (p.clamp(self.power[0], self.power[1]) * (self.fov_at(p) * 0.5).tan()).atan()
    }
    /// The exit pupil's diameter (m) at power `p`.
    pub fn exit_pupil(&self, p: f64) -> f64 {
        self.objective / p.clamp(self.power[0], self.power[1])
    }
    /// The range (m) the stadia match at power `p` in the auto-ranging mode: the reticle stands still in the eye
    /// (second focal plane) while the picture grows with the power, so the stadia span 1 m (or 30 in) at a range in
    /// proportion to the power; the cam's ends (3x at 300 m, 9x at 900 m) fix the constant at 100 m per power.
    pub fn range_for_power(&self, p: f64) -> f64 {
        self.cam[0] * p.clamp(self.power[0], self.power[1]) / self.power[0]
    }
    pub fn power_for_range(&self, r: f64) -> f64 {
        (r / self.cam[0] * self.power[0]).clamp(self.power[0], self.power[1])
    }
    /// The reticle's features as apparent angles (rad, constant: second focal plane): (the 1 m stadia's height, the
    /// dots' offset from the centre).
    pub fn reticle_apparent(&self) -> (f64, f64) {
        let p = self.power[0];
        let r = self.range_for_power(p);
        match self.reticle {
            Reticle::Art2 => (p * 1.0 / r, p * 30.0 * IN / r),
            Reticle::Art1 => (p * 30.0 * IN / r, p * 30.0 * IN / r),
        }
    }
    /// The bore's elevation (rad) above the telescope's line to hit at `range` (m), with the M80 from the telescope's
    /// height: `ballistics::zero_angle` (standard atmosphere).
    pub fn bore_angle(&self, range: f64) -> f64 {
        b::zero_angle(
            round(),
            range,
            &b::TrajectoryOptions { sight_height: self.height, x_max: range.max(1000.0), ..Default::default() },
        )
    }
    /// The cam's lift of the telescope's line (rad, the line turned down against the bore) at `range`, relative to the
    /// 300 m zero: what the cam is cut to (TC 23-14: "the ballistic cam raises and lowers the scope to compensate
    /// for elevation").
    pub fn cam_angle(&self, range: f64) -> f64 {
        self.bore_angle(range.clamp(self.cam[0], self.cam[1])) - self.bore_angle(self.zero)
    }
    /// What the eye sees through the eyepiece in the direction `tan` (the apparent direction's tangents off the
    /// axis), with the eye's pupil `offset` (m, across the axis) and `dist` (m) behind the eyepiece, at power `p`: the
    /// share of the eye's pupil that the exit pupil lights (0..1; 1 = the whole pupil). The rays the pupil takes in
    /// from that direction cross the exit pupil's plane (at the eye relief) shifted by `(dist - eye_relief) tan`; the
    /// light is the overlap of two discs. On the axis at the eye relief the whole field is lit; off the axis it
    /// dims and goes black from one side; too near or too far the field's edge goes black first and the black
    /// closes in (the bright disc shrinks).
    pub fn eye_box(&self, tan: [f64; 2], offset: [f64; 2], dist: f64, p: f64) -> f64 {
        let re = self.eye_pupil * 0.5;
        let rp = self.exit_pupil(p) * 0.5;
        let s = dist - self.eye_relief;
        let c = [offset[0] + s * tan[0], offset[1] + s * tan[1]];
        let d = (c[0] * c[0] + c[1] * c[1]).sqrt();
        circle_overlap(d, re, rp) / (PI * re * re)
    }
}

/// The area common to two discs of radii `r1`, `r2` whose centres are `d` apart.
pub fn circle_overlap(d: f64, r1: f64, r2: f64) -> f64 {
    if d >= r1 + r2 {
        return 0.0;
    }
    if d <= (r1 - r2).abs() {
        let r = r1.min(r2);
        return PI * r * r;
    }
    let a = ((d * d + r1 * r1 - r2 * r2) / (2.0 * d * r1)).clamp(-1.0, 1.0).acos();
    let b = ((d * d + r2 * r2 - r1 * r1) / (2.0 * d * r2)).clamp(-1.0, 1.0).acos();
    r1 * r1 * (a - a.sin() * a.cos()) + r2 * r2 * (b - b.sin() * b.cos())
}
