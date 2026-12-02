//! The game's seeded generators, bit for bit. Each constructor names the JS source whose seeding it reproduces:
//! the game has several small generators that differ only in how the seed is stirred in, and a replay needs the same one.

use crate::jsmath::{round, to_int32};

/// mulberry32. All arithmetic is modulo 2^32, as the JS `| 0` / `Math.imul` / `>>>` spelling works out.
#[derive(Clone, Debug)]
pub struct Mulberry32 {
    a: u32,
}

impl Mulberry32 {
    /// `mulberry32(seed)` of game/js/units/infantry/medical.js (state = `seed >>> 0`). Also the golden exporters' generator
    /// (tools/golden/lib.mjs `mulberry32`, `sampler`, `seedRandom`).
    pub fn new(seed: u32) -> Self {
        Mulberry32 { a: seed }
    }

    /// `rng(seed)` of game/js/world/rng.js (state = `(seed | 0) ^ 0x9e3779b9`): towns, roads, farms, the lived-in world.
    pub fn world(seed: i32) -> Self {
        Mulberry32 { a: (seed as u32) ^ 0x9e37_79b9 }
    }

    /// The generator's cursor (the JS closure's `a`), for a snapshot. `Mulberry32::new(state)` resumes from it.
    #[inline]
    pub fn state(&self) -> u32 {
        self.a
    }

    /// The next value in [0, 1).
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6D2B_79F5);
        let a = self.a;
        let mut t = (a ^ (a >> 15)).wrapping_mul(1 | a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }

    /// `r.range(lo, hi)`.
    #[inline]
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next_f64() * (hi - lo)
    }

    /// `r.int(lo, hi)`: an integer in lo..=hi.
    #[inline]
    pub fn int(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (self.next_f64() * (hi - lo + 1.0)).floor()
    }

    /// `r.pick(a)`: the index it picks in a list of `len`.
    #[inline]
    pub fn pick_index(&mut self, len: usize) -> usize {
        (self.next_f64() * len as f64).floor() as usize
    }

    /// `r.chance(p)`.
    #[inline]
    pub fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }
}

/// `hash2(i, j, s)` of game/js/world/rng.js: integer lattice hash -> [0, 1). The arguments are coerced with `| 0` as in JS.
pub fn hash2(i: f64, j: f64, s: f64) -> f64 {
    let (i, j, s) = (to_int32(i), to_int32(j), to_int32(s));
    // Math.imul(i,374761393) + Math.imul(j,668265263) + Math.imul(s,2147483647) | 0: the sum of three int32 is exact
    // in a double, then wraps; wrapping adds give the same bits.
    let mut h =
        i.wrapping_mul(374761393).wrapping_add(j.wrapping_mul(668265263)).wrapping_add(s.wrapping_mul(2147483647))
            as u32;
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    (h as f64) / 4294967296.0
}

/// `seedOf(x, z, s)` of game/js/world/rng.js.
pub fn seed_of(x: f64, z: f64, s: f64) -> i32 {
    let xi = to_int32(round(x));
    let zi = to_int32(round(z));
    xi.wrapping_mul(73856093) ^ zi.wrapping_mul(19349663) ^ to_int32(s).wrapping_mul(83492791)
}

/// `sfc32(seed)` of game/js/sim/rng.js: the seeded `Math.random` of SIM MODE (CPU-vs-CPU war replays).
#[derive(Clone, Debug)]
pub struct Sfc32 {
    a: u32,
    b: u32,
    c: u32,
    d: u32,
}

impl Sfc32 {
    pub fn new(seed: u32) -> Self {
        let mut g = Sfc32 { a: 0x9e37_79b9, b: 0x243f_6a88, c: 0xb7e1_5162, d: seed ^ 0xdead_beef };
        for _ in 0..16 {
            g.next_f64(); // stir the seed in
        }
        g
    }

    /// `stream(seed, salt)`: a private stream for the CPU commanders' own dice. `seed * 2654435761 + salt * 40503` is
    /// computed in doubles in JS and then coerced with `>>> 0`.
    pub fn stream(seed: f64, salt: f64) -> Self {
        Sfc32::new(crate::jsmath::to_uint32(seed * 2654435761.0 + salt * 40503.0))
    }

    /// The four state words `[a, b, c, d]`, for a snapshot.
    #[inline]
    pub fn state(&self) -> [u32; 4] {
        [self.a, self.b, self.c, self.d]
    }

    /// Resumes from a snapshot taken with [`Sfc32::state`] (no stirring).
    #[inline]
    pub fn from_state(s: [u32; 4]) -> Self {
        Sfc32 { a: s[0], b: s[1], c: s[2], d: s[3] }
    }

    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        let mut t = self.a.wrapping_add(self.b);
        self.a = self.b ^ (self.b >> 9);
        self.b = self.c.wrapping_add(self.c << 3);
        self.c = (self.c << 21) | (self.c >> 11);
        self.d = self.d.wrapping_add(1);
        t = t.wrapping_add(self.d);
        self.c = self.c.wrapping_add(t);
        (t as f64) / 4294967296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_unit_interval_and_repeatable() {
        let mut a = Mulberry32::new(1980);
        let mut b = Mulberry32::new(1980);
        for _ in 0..1000 {
            let v = a.next_f64();
            assert!((0.0..1.0).contains(&v));
            assert_eq!(v.to_bits(), b.next_f64().to_bits());
        }
        let mut s = Sfc32::new(42);
        for _ in 0..1000 {
            assert!((0.0..1.0).contains(&s.next_f64()));
        }
        assert!((0.0..1.0).contains(&hash2(12.0, -7.0, 3.0)));
    }
}
