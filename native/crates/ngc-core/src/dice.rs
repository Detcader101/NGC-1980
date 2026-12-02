//! `Math.random` for the war: the generator a run draws its dice from (SIM MODE: `sfc32(seed)` of sim/rng.js; the
//! golden exporters: mulberry32 through `seedRandom`). Every draw goes through one [`Dice`], in the JS order: one
//! draw out of order derails everything after it.

use crate::rng::{Mulberry32, Sfc32};

/// A source of `Math.random()` values.
pub trait Dice {
    fn random(&mut self) -> f64;
}

impl Dice for Mulberry32 {
    #[inline]
    fn random(&mut self) -> f64 {
        self.next_f64()
    }
}

impl Dice for Sfc32 {
    #[inline]
    fn random(&mut self) -> f64 {
        self.next_f64()
    }
}

impl<D: Dice + ?Sized> Dice for &mut D {
    #[inline]
    fn random(&mut self) -> f64 {
        (**self).random()
    }
}

/// A generator that counts its draws (`seedMath`'s `R.calls`, the exporters' cursor).
#[derive(Clone, Debug)]
pub struct Counted<D> {
    pub g: D,
    pub calls: u64,
}

impl<D> Counted<D> {
    pub fn new(g: D) -> Self {
        Counted { g, calls: 0 }
    }
}

impl<D: Dice> Dice for Counted<D> {
    #[inline]
    fn random(&mut self) -> f64 {
        self.calls += 1;
        self.g.random()
    }
}

/// `rnd(a, b)` as war.js and its modules write it: `b === undefined ? Math.random() * a : a + Math.random() * (b - a)`.
#[inline]
pub fn rnd(d: &mut dyn Dice, a: f64, b: Option<f64>) -> f64 {
    match b {
        None => d.random() * a,
        Some(b) => a + d.random() * (b - a),
    }
}

/// `rnd(a, b)` with both bounds.
#[inline]
pub fn rnd2(d: &mut dyn Dice, a: f64, b: f64) -> f64 {
    a + d.random() * (b - a)
}

/// `sfc32(seed)` of sim/rng.js (`seed >>> 0` in the JS).
pub fn sfc32(seed: f64) -> Sfc32 {
    Sfc32::new(crate::jsmath::to_uint32(seed))
}

/// `stream(seed, salt)` of sim/rng.js: a private stream for the CPU commanders' own dice.
pub fn stream(seed: f64, salt: f64) -> Sfc32 {
    Sfc32::stream(seed, salt)
}
