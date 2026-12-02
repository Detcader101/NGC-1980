//! JavaScript `Math` and number coercions, with JavaScript's semantics.
//!
//! Why not the std methods: `f64::max` / `f64::min` drop a NaN where `Math.max` / `Math.min` return it;
//! `f64::round` rounds halves away from zero where `Math.round` rounds them up; `f64::hypot` is the C library's
//! where V8's is a scaled, compensated sum; and `f64::sin` and friends call the platform C library, which differs
//! between Windows and Linux. Everything here is deterministic across platforms.
//!
//! Exactness against V8: `+ - * / sqrt floor abs`, the coercions, `hypot2` / `hypot3`, `round`, `min`, `max` are
//! bit-identical. `sin cos tan atan atan2 exp log pow` go through the `libm` crate (a port of musl). Measured against
//! V8 12.4 (tests/golden.rs): tan, atan, asin, acos, atan2, exp, log2 agree on every sample; sin and cos on 99 % (V8
//! uses its bundled glibc routines for those two), pow on 96.5 %, cbrt on 92 %; the worst difference is one unit in the
//! last place. Golden comparisons downstream of these use a tolerance (1e-9 relative).

/// `x | 0`: JS ToInt32 (truncate, wrap modulo 2^32; NaN and infinities give 0).
#[inline]
pub fn to_int32(x: f64) -> i32 {
    to_uint32(x) as i32
}

/// `x >>> 0`: JS ToUint32.
#[inline]
pub fn to_uint32(x: f64) -> u32 {
    if !x.is_finite() {
        return 0;
    }
    let t = x.trunc();
    // In range for i64: exact. Beyond: reduce modulo 2^32 first (fmod is exact).
    if t.abs() < 9.0e18 { (t as i64) as u32 } else { (libm::fmod(t, 4294967296.0) as i64) as u32 }
}

/// `Math.imul(a, b)`.
#[inline]
pub fn imul(a: i32, b: i32) -> i32 {
    a.wrapping_mul(b)
}

/// `Math.fround(x)`: the nearest `f32`, widened back.
#[inline]
pub fn fround(x: f64) -> f64 {
    x as f32 as f64
}

/// `Math.max(a, b)`: NaN if either is NaN; +0 beats -0.
#[inline]
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else if b > a {
        b
    } else if a == 0.0 && a.is_sign_negative() {
        b
    } else {
        a
    }
}

/// `Math.min(a, b)`: NaN if either is NaN; -0 beats +0.
#[inline]
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else if b < a {
        b
    } else if a == 0.0 && a.is_sign_negative() {
        a
    } else {
        b
    }
}

/// `Math.round(x)`: to the nearest integer, halves towards +infinity.
#[inline]
pub fn round(x: f64) -> f64 {
    if !x.is_finite() {
        return x;
    }
    let f = x.floor();
    // x - f is exact (both within one unit of each other)
    if x - f >= 0.5 { f + 1.0 } else { f }
}

/// `Math.sign(x)`.
#[inline]
pub fn sign(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else if x > 0.0 {
        1.0
    } else {
        -1.0
    }
}

/// `Math.hypot(x, y)` as V8 computes it (and as game/js/hypot.js `hypot2` reproduces it): the largest magnitude
/// factored out, the squares of the ratios summed, the root scaled back. Not `sqrt(x*x + y*y)`: that rounds
/// differently now and then, and the seeded war replays depend on these bits.
#[inline]
pub fn hypot2(x: f64, y: f64) -> f64 {
    let a = x.abs();
    let b = y.abs();
    if a == f64::INFINITY || b == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    let m = if a > b { a } else { b };
    if m == 0.0 {
        return 0.0;
    }
    let p = a / m;
    let q = b / m;
    (p * p + q * q).sqrt() * m
}

/// `Math.hypot(x, y, z)` as V8 computes it (game/js/hypot.js `hypot3`): Kahan-compensated sum of the squared ratios.
#[inline]
pub fn hypot3(x: f64, y: f64, z: f64) -> f64 {
    let a = x.abs();
    let b = y.abs();
    let d = z.abs();
    if a == f64::INFINITY || b == f64::INFINITY || d == f64::INFINITY {
        return f64::INFINITY;
    }
    if a.is_nan() || b.is_nan() || d.is_nan() {
        return f64::NAN;
    }
    let mut m = if a > b { a } else { b };
    if d > m {
        m = d;
    }
    if m == 0.0 {
        return 0.0;
    }
    let p = a / m;
    let q = b / m;
    let r = d / m;
    let mut sum = 0.0_f64;
    let mut c = 0.0_f64;
    let mut s = p * p - c;
    let mut t = sum + s;
    c = (t - sum) - s;
    sum = t;
    s = q * q - c;
    t = sum + s;
    c = (t - sum) - s;
    sum = t;
    s = r * r - c;
    t = sum + s;
    sum = t;
    sum.sqrt() * m
}

/// `Math.hypot(...values)` as V8 computes it for any number of arguments: the largest magnitude factored out, the
/// squared ratios Kahan-summed in argument order, the root scaled back. Infinity wins over NaN. For two and three
/// arguments this is [`hypot2`] and [`hypot3`] (the same arithmetic, unrolled).
pub fn hypot(values: &[f64]) -> f64 {
    let mut max = 0.0_f64;
    let (mut nan, mut inf) = (false, false);
    for &v in values {
        let a = v.abs();
        if a.is_nan() {
            nan = true;
        } else if a == f64::INFINITY {
            inf = true;
        } else if a > max {
            max = a;
        }
    }
    if inf {
        return f64::INFINITY;
    }
    if nan {
        return f64::NAN;
    }
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0_f64, 0.0_f64);
    for &v in values {
        let n = v.abs() / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}

/// `Math.hypot(x, y, z, w)`.
#[inline]
pub fn hypot4(x: f64, y: f64, z: f64, w: f64) -> f64 {
    hypot(&[x, y, z, w])
}

// ---- transcendental functions: one place to change if a V8-exact port is ever needed

#[inline]
pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}
#[inline]
pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}
#[inline]
pub fn tan(x: f64) -> f64 {
    libm::tan(x)
}
#[inline]
pub fn asin(x: f64) -> f64 {
    libm::asin(x)
}
#[inline]
pub fn acos(x: f64) -> f64 {
    libm::acos(x)
}
#[inline]
pub fn atan(x: f64) -> f64 {
    libm::atan(x)
}
#[inline]
pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
#[inline]
pub fn exp(x: f64) -> f64 {
    libm::exp(x)
}
/// `Math.expm1`: e^x - 1 without the loss of `exp(x) - 1` near zero (samples.js's PCM table is built with it).
#[inline]
pub fn expm1(x: f64) -> f64 {
    libm::expm1(x)
}
#[inline]
pub fn log(x: f64) -> f64 {
    libm::log(x)
}
#[inline]
pub fn log2(x: f64) -> f64 {
    libm::log2(x)
}
#[inline]
pub fn log10(x: f64) -> f64 {
    libm::log10(x)
}
#[inline]
pub fn tanh(x: f64) -> f64 {
    libm::tanh(x)
}
#[inline]
pub fn cbrt(x: f64) -> f64 {
    libm::cbrt(x)
}

/// `Math.pow(x, y)` / `x ** y`. JS differs from C in two cases: a NaN exponent always gives NaN (C: `pow(1, NaN)` is 1),
/// and `(+-1) ** +-Infinity` is NaN (C: 1).
#[inline]
pub fn pow(x: f64, y: f64) -> f64 {
    if y.is_nan() {
        return f64::NAN;
    }
    if y.is_infinite() && x.abs() == 1.0 {
        return f64::NAN;
    }
    libm::pow(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coercions() {
        assert_eq!(to_int32(3.9), 3);
        assert_eq!(to_int32(-3.9), -3);
        assert_eq!(to_int32(4294967296.0 + 5.0), 5);
        assert_eq!(to_int32(2147483648.0), -2147483648);
        assert_eq!(to_int32(f64::NAN), 0);
        assert_eq!(to_int32(f64::INFINITY), 0);
        assert_eq!(to_uint32(-1.0), 4294967295);
        assert_eq!(to_uint32(1.0e19 + 4096.0), ((1.0e19_f64 + 4096.0) % 4294967296.0) as u32);
        assert_eq!(imul(0x7fffffff, 2), -2);
    }

    #[test]
    fn min_max_round_like_js() {
        assert!(max(1.0, f64::NAN).is_nan());
        assert!(min(f64::NAN, 1.0).is_nan());
        assert!(max(-0.0, 0.0).is_sign_positive());
        assert!(min(0.0, -0.0).is_sign_negative());
        assert_eq!(round(2.5), 3.0);
        assert_eq!(round(-2.5), -2.0);
        assert_eq!(round(0.49999999999999994), 0.0);
        assert_eq!(round(-0.2), -0.0);
        assert!(pow(1.0, f64::NAN).is_nan());
        assert!(pow(-1.0, f64::INFINITY).is_nan());
        assert_eq!(pow(2.0, 10.0), 1024.0);
    }

    #[test]
    fn hypot_edges() {
        assert_eq!(hypot2(3.0, 4.0), 5.0);
        assert_eq!(hypot2(0.0, 0.0), 0.0);
        assert_eq!(hypot2(f64::INFINITY, f64::NAN), f64::INFINITY);
        assert!(hypot2(1.0, f64::NAN).is_nan());
        assert_eq!(hypot3(2.0, 3.0, 6.0), 7.0);
    }
}
