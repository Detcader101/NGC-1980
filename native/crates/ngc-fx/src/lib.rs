//! The game's effects as a simulation: soft particles (fire, sparks, smoke, spray, dust), burning wrecks, debris
//! that bounces and stays, scorch marks and craters, wakes and ripples (game/js/fx.js), and the emitters layered on
//! them (renderkit/gamefx.js, effects.js).
//!
//! Engine-free: the program draws what this crate hands it. The brief is docs/ngc1980/native-briefs/fx.md; what is
//! ported and how it was checked is in docs/ngc1980/findings/native-fx.md.

pub mod debris;
pub mod decals;
pub mod dmgviews;
pub mod effects;
pub mod fog;
pub mod fx;
pub mod gamefx;
pub mod pool;
pub mod streaks;
pub mod wash;

pub use debris::{Debris, Piece};
pub use decals::{Decal, DecalSpec, Decals};
pub use fx::{Emitter, EmitterId, ExplodeOpts, Follow, Fx, Host, Impact, splash};
pub use gamefx::{BURST_SLOTS, FIRE_SLOTS, GameParticles};
pub use pool::{Motion, Pool, PoolDraw};
pub use streaks::{StreakMotion, Streaks, WEAPON, Weapon, weapon};
pub use wash::{Rotor, rotor_wash};

use ngc_core::dice::Dice;

/// fx.js `rnd(a)`: `Math.random() * a`.
#[inline]
pub(crate) fn r1(d: &mut dyn Dice, a: f64) -> f64 {
    d.random() * a
}

/// fx.js `rnd(a, b)`: `a + Math.random() * (b - a)`.
#[inline]
pub(crate) fn r2(d: &mut dyn Dice, a: f64, b: f64) -> f64 {
    a + d.random() * (b - a)
}
