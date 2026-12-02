//! `THREE.Color` (r170) with three's colour management as the game runs it: enabled, working space linear sRGB.
//! So a hex colour (`new THREE.Color(0x4a5a3a)`, `setHex`) is read as sRGB and stored linear; `setRGB` and `setHSL`
//! take working-space (linear) values as they are; `getHex` converts back to sRGB.

use super::Matrix3;
use super::math_utils::{clamp, euclidean_modulo, lerp};
use crate::jsmath as m;

/// three's `SRGBToLinear`.
#[inline]
pub fn srgb_to_linear(c: f64) -> f64 {
    if c < 0.04045 { 0.0773993808 * c } else { m::pow(0.9478672986 * c + 0.0521327014, 2.4) }
}

/// three's `LinearToSRGB`.
#[inline]
pub fn linear_to_srgb(c: f64) -> f64 {
    if c < 0.0031308 { 12.92 * c } else { 1.055 * m::pow(c, 0.41666) - 0.055 }
}

fn hue2rgb(p: f64, q: f64, mut t: f64) -> f64 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * 6.0 * (2.0 / 3.0 - t);
    }
    p
}

/// `THREE.Color`: r, g, b in the working (linear sRGB) space. The default is white, as in three.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Default for Color {
    fn default() -> Self {
        Color::WHITE
    }
}

impl Color {
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0 };
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0 };

    /// `new THREE.Color(hex)` / `setHex(hex)`: an sRGB hex colour, stored linear.
    pub fn from_hex(hex: f64) -> Self {
        let h = m::to_int32(hex.floor());
        Color { r: ((h >> 16) & 255) as f64 / 255.0, g: ((h >> 8) & 255) as f64 / 255.0, b: (h & 255) as f64 / 255.0 }
            .convert_srgb_to_linear()
    }

    /// `new THREE.Color(r, g, b)` / `setRGB(r, g, b)`: working-space values, taken as they are.
    #[inline]
    pub const fn rgb(r: f64, g: f64, b: f64) -> Self {
        Color { r, g, b }
    }

    /// `setScalar(s)`.
    #[inline]
    pub const fn splat(s: f64) -> Self {
        Color { r: s, g: s, b: s }
    }

    /// `setHSL(h, s, l)` in the working space.
    pub fn from_hsl(h: f64, s: f64, l: f64) -> Self {
        // h, s, l ranges are in 0.0 - 1.0
        let h = euclidean_modulo(h, 1.0);
        let s = clamp(s, 0.0, 1.0);
        let l = clamp(l, 0.0, 1.0);
        if s == 0.0 {
            Color { r: l, g: l, b: l }
        } else {
            let p = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
            let q = 2.0 * l - p;
            Color { r: hue2rgb(q, p, h + 1.0 / 3.0), g: hue2rgb(q, p, h), b: hue2rgb(q, p, h - 1.0 / 3.0) }
        }
    }

    /// `copySRGBToLinear(this)` / `convertSRGBToLinear()`.
    #[inline]
    pub fn convert_srgb_to_linear(self) -> Self {
        Color { r: srgb_to_linear(self.r), g: srgb_to_linear(self.g), b: srgb_to_linear(self.b) }
    }

    /// `copyLinearToSRGB(this)` / `convertLinearToSRGB()`.
    #[inline]
    pub fn convert_linear_to_srgb(self) -> Self {
        Color { r: linear_to_srgb(self.r), g: linear_to_srgb(self.g), b: linear_to_srgb(self.b) }
    }

    /// `getHex()`: the sRGB hex of this (linear) colour.
    pub fn get_hex(self) -> u32 {
        let c = self.convert_linear_to_srgb();
        let ch = |v: f64| m::round(clamp(v * 255.0, 0.0, 255.0));
        (ch(c.r) * 65536.0 + ch(c.g) * 256.0 + ch(c.b)) as u32
    }

    /// `getHexString()`.
    pub fn get_hex_string(self) -> String {
        format!("{:06x}", self.get_hex())
    }

    /// `getHSL(target)` in the working space: (h, s, l).
    pub fn get_hsl(self) -> (f64, f64, f64) {
        let (r, g, b) = (self.r, self.g, self.b);
        let max = m::max(m::max(r, g), b);
        let min = m::min(m::min(r, g), b);
        let (hue, saturation);
        let lightness = (min + max) / 2.0;
        if min == max {
            hue = 0.0;
            saturation = 0.0;
        } else {
            let delta = max - min;
            saturation = if lightness <= 0.5 { delta / (max + min) } else { delta / (2.0 - max - min) };
            // three's `switch (max)`: the first matching case, r before g before b
            let h = if max == r {
                (g - b) / delta + if g < b { 6.0 } else { 0.0 }
            } else if max == g {
                (b - r) / delta + 2.0
            } else {
                (r - g) / delta + 4.0
            };
            hue = h / 6.0;
        }
        (hue, saturation, lightness)
    }

    /// `offsetHSL(h, s, l)`.
    pub fn offset_hsl(self, h: f64, s: f64, l: f64) -> Self {
        let (h0, s0, l0) = self.get_hsl();
        Color::from_hsl(h0 + h, s0 + s, l0 + l)
    }

    #[inline]
    pub fn add(self, c: Color) -> Self {
        Color { r: self.r + c.r, g: self.g + c.g, b: self.b + c.b }
    }

    #[inline]
    pub fn add_scalar(self, s: f64) -> Self {
        Color { r: self.r + s, g: self.g + s, b: self.b + s }
    }

    /// `sub(c)`: clamped at 0, as three does.
    #[inline]
    pub fn sub(self, c: Color) -> Self {
        Color { r: m::max(0.0, self.r - c.r), g: m::max(0.0, self.g - c.g), b: m::max(0.0, self.b - c.b) }
    }

    #[inline]
    pub fn multiply(self, c: Color) -> Self {
        Color { r: self.r * c.r, g: self.g * c.g, b: self.b * c.b }
    }

    #[inline]
    pub fn multiply_scalar(self, s: f64) -> Self {
        Color { r: self.r * s, g: self.g * s, b: self.b * s }
    }

    /// `lerp(color, alpha)`.
    #[inline]
    pub fn lerp(self, c: Color, alpha: f64) -> Self {
        Color {
            r: self.r + (c.r - self.r) * alpha,
            g: self.g + (c.g - self.g) * alpha,
            b: self.b + (c.b - self.b) * alpha,
        }
    }

    /// `lerpColors(c1, c2, alpha)`.
    #[inline]
    pub fn lerp_colors(c1: Color, c2: Color, alpha: f64) -> Self {
        Color { r: c1.r + (c2.r - c1.r) * alpha, g: c1.g + (c2.g - c1.g) * alpha, b: c1.b + (c2.b - c1.b) * alpha }
    }

    /// `lerpHSL(color, alpha)`.
    pub fn lerp_hsl(self, c: Color, alpha: f64) -> Self {
        let (h1, s1, l1) = self.get_hsl();
        let (h2, s2, l2) = c.get_hsl();
        Color::from_hsl(lerp(h1, h2, alpha), lerp(s1, s2, alpha), lerp(l1, l2, alpha))
    }

    /// `applyMatrix3(m)`.
    #[inline]
    pub fn apply_matrix3(self, mat: &Matrix3) -> Self {
        let (r, g, b) = (self.r, self.g, self.b);
        let e = &mat.elements;
        Color {
            r: e[0] * r + e[3] * g + e[6] * b,
            g: e[1] * r + e[4] * g + e[7] * b,
            b: e[2] * r + e[5] * g + e[8] * b,
        }
    }

    #[inline]
    pub fn from_array(array: &[f64], offset: usize) -> Self {
        Color { r: array[offset], g: array[offset + 1], b: array[offset + 2] }
    }

    #[inline]
    pub fn to_array(self) -> [f64; 3] {
        [self.r, self.g, self.b]
    }
}
