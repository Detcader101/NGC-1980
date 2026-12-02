//! The man on foot heard: what foot.rs hands the sound each frame (`ngc_audio::onfoot`'s calls, made by its binding
//! from `MarineSim`'s events) and the host's facts the binding needs, read from the program's world. Engine-free.
//!
//! - **What his boots stand on** (marine.js `floorSurface`): the walker's `plat`, `onGround` and height, and the
//!   terrain there (`ctx.terrainH`: the zone's ground, not her deck).
//! - **Where he stands** (the native weight layer's place, read only in a frame with a shot): on her deck (`plat`, or
//!   the ground's `deck` surface) the steel deck; between buildings when hard walls at least 2.5 m above his feet stand
//!   within [`TOWN_R`] on two sides (their nearest points at least [`TOWN_SPREAD`] apart as seen from him: the
//!   program's buildings and walls, `ngc_world::solid` through the ground's collider sources); else open ground.

use crate::footworld::FootGround;
use ngc_audio::onfoot::FootCall;
use ngc_audio::weight::Place;
use ngc_core::jsmath as m;
use ngc_ground::root::ground::GroundWorld;
use ngc_infantry::marinesim::MarineSim;
use serde_json::Value;

/// How far walls answer a shot as a street does (m).
pub const TOWN_R: f64 = 20.0;
/// The least angle between two walls' nearest points, seen from him, for "between buildings" (rad: 100 degrees).
pub const TOWN_SPREAD: f64 = 100.0 * std::f64::consts::PI / 180.0;

/// What foot.rs hands the sound (sound.rs `foot` plays it after foot.rs's frame).
#[derive(Default)]
pub struct FootSound {
    /// this frame's calls, in the source's order (cleared at the start of each frame on foot or not)
    pub calls: Vec<FootCall>,
    /// the native departures are on (`NGC_SOUND` not `js`)
    pub native: bool,
    /// the services' effects the binding has no sound for (name, count): the report's
    pub unbound: Vec<(String, u64)>,
    /// the place of each shot so far (open, town, deck), for the report
    pub places: [u64; 3],
}

impl FootSound {
    pub fn unbound(&mut self, name: &str) {
        match self.unbound.iter_mut().find(|(n, _)| n == name) {
            Some((_, k)) => *k += 1,
            None => self.unbound.push((name.to_string(), 1)),
        }
    }
}

/// The world's answers the binding needs, read inside the frame's world.
#[derive(Clone, Copy, Debug)]
pub struct Floor {
    pub plat: bool,
    pub on_ground: bool,
    pub y: f64,
    pub terrain_h: f64,
    pub place: Place,
}

fn n(v: &Value, k: &str) -> f64 {
    v[k].as_f64().unwrap_or(0.0)
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(x) => x.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `floorSurface`'s inputs now, and (when `shot`) where he stands.
pub fn floor(ms: &MarineSim, w: &mut FootGround, shot: bool) -> Floor {
    let s = &ms.walker.state;
    let (x, y, z) = (n(s, "x"), n(s, "y"), n(s, "z"));
    let plat = truthy(&s["plat"]);
    let terrain_h = w.g.terrain_h(x, z);
    let place = if !shot {
        Place::Open
    } else if plat || s["surface"] == "deck" {
        Place::Deck
    } else if between_walls(w, x, y, z) {
        Place::Town
    } else {
        Place::Open
    };
    Floor { plat, on_ground: s["onGround"] == true, y, terrain_h, place }
}

/// Hard walls standing on two sides of (x, z) within [`TOWN_R`].
fn between_walls(w: &mut FootGround, x: f64, y: f64, z: f64) -> bool {
    let mut bearings: Vec<f64> = Vec::new();
    for k in 0..w.g.collider_source_count() {
        for c in w.g.collider_source(k, x, z, TOWN_R) {
            let Some(hl) = c.hl else { continue };
            if c.soft || c.y1.unwrap_or(f64::INFINITY) < y + 2.5 {
                continue;
            }
            // its nearest point (ground.js `pushBox`'s frame)
            let (co, si) = (m::cos(c.yaw), m::sin(c.yaw));
            let (dx, dz) = (x - c.x, z - c.z);
            let (lx, lz) = (dx * co - dz * si, dx * si + dz * co);
            let (vx, vz) = (lx.clamp(-c.hw, c.hw) - lx, lz.clamp(-hl, hl) - lz);
            let d = vx.hypot(vz);
            if d >= TOWN_R {
                continue;
            }
            if d < 1e-6 {
                return true; // inside a building's box: walls all round
            }
            let (wx, wz) = (vx * co + vz * si, -vx * si + vz * co);
            bearings.push(wz.atan2(wx));
        }
    }
    bearings.iter().enumerate().any(|(i, a)| {
        bearings[i + 1..].iter().any(|b| {
            let mut d = (a - b).abs() % std::f64::consts::TAU;
            if d > std::f64::consts::PI {
                d = std::f64::consts::TAU - d;
            }
            d >= TOWN_SPREAD
        })
    })
}
