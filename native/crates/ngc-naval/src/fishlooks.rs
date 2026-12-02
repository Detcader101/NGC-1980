//! `game/js/units/naval/fishlooks.js`: the fish roster's pigment (readable low-poly field marks per species, in linear
//! RGB) and the pattern atlas the fish shader samples (128 x 32 per species, RGBA8). The atlas is data the renderer
//! uploads; the meshes and shaders that use it (sealifegfx.js) are the renderer's.
//!
//! Coordinates: `s` runs tail -> nose, `tone` belly -> back.

use ngc_core::jsmath::{self, cos, hypot2, pow, sin};

/// A row of `FISH_LOOK`: body shape (height, width, tail span, dorsal height), tail lobes, profile (fork depth, head
/// fullness, pectoral span, dorsal shift), the colours (hex) and the pattern family.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FishLook {
    pub key: &'static str,
    pub shape: [f64; 4],
    pub tail: [f64; 2],
    pub profile: [f64; 4],
    pub back: u32,
    pub side: u32,
    pub belly: u32,
    pub fin: u32,
    pub pattern: &'static str,
}
const fn look(
    key: &'static str,
    shape: [f64; 4],
    tail: [f64; 2],
    profile: [f64; 4],
    back: u32,
    side: u32,
    belly: u32,
    fin: u32,
    pattern: &'static str,
) -> FishLook {
    FishLook { key, shape, tail, profile, back, side, belly, fin, pattern }
}
/// `FISH_LOOK`, in fishsim.js's SPECIES order.
pub const FISH_LOOK: [FishLook; 12] = [
    look(
        "sardine",
        [0.85, 0.72, 0.95, 0.75],
        [1.0, 1.0],
        [0.025, 1.0, 1.0, 0.0],
        0x254c55,
        0xbac4c6,
        0xe6eced,
        0x6c7a80,
        "flank-spots",
    ),
    look(
        "mackerel",
        [0.82, 0.8, 1.15, 0.9],
        [1.0, 1.0],
        [0.035, 0.9, 0.9, 0.0],
        0x285a55,
        0xabbec0,
        0xe2e6e6,
        0x52605e,
        "wavy-dorsal-bars",
    ),
    look(
        "mullet",
        [1.0, 0.98, 0.85, 1.0],
        [1.0, 1.0],
        [-0.025, 1.25, 1.0, 0.0],
        0x565f58,
        0xaeb5ae,
        0xd8dad4,
        0x5c6260,
        "longitudinal-lines",
    ),
    look(
        "amberjack",
        [1.12, 0.8, 1.3, 0.9],
        [1.0, 1.0],
        [0.035, 1.0, 1.0, 0.0],
        0x535354,
        0xb2b4aa,
        0xd8d5cc,
        0x8c7a42,
        "amber-flank-band",
    ),
    look(
        "bonito",
        [0.98, 0.9, 1.35, 0.85],
        [1.0, 1.0],
        [0.04, 0.9, 0.85, 0.0],
        0x284d65,
        0xb4c2cb,
        0xe8ecee,
        0x3a4a58,
        "oblique-dorsal-bars",
    ),
    look(
        "flyingfish",
        [0.72, 0.72, 1.15, 0.55],
        [0.8, 1.35],
        [0.015, 1.1, 1.0, 0.0],
        0x264b72,
        0xadbed1,
        0xeef2f6,
        0x55708e,
        "blue-silver",
    ),
    look(
        "bream",
        [1.8, 0.7, 1.05, 1.15],
        [1.0, 1.0],
        [0.015, 1.05, 1.0, 0.0],
        0x7d817d,
        0xc8cbc5,
        0xe2e2de,
        0x5a605a,
        "two-black-bands",
    ),
    look(
        "damsel",
        [1.55, 0.75, 1.15, 1.15],
        [1.1, 1.1],
        [0.04, 1.08, 1.0, 0.0],
        0x353831,
        0x514d3e,
        0x6a6554,
        0x292e2d,
        "light-scale-centres",
    ),
    look(
        "shark",
        [0.68, 0.78, 1.55, 2.8],
        [1.45, 0.55],
        [-0.01, 1.18, 2.0, 0.11],
        0x777b76,
        0x9b9f98,
        0xe2e0d8,
        0x686e68,
        "plain-countershade",
    ),
    look(
        "ray",
        [1.0, 1.0, 1.0, 1.0],
        [1.0, 1.0],
        [0.0, 1.0, 1.0, 0.0],
        0x5a4a32,
        0x5a4a32,
        0xe8e4dc,
        0x5a4a32,
        "specialized",
    ),
    look(
        "jelly",
        [1.0, 1.0, 1.0, 1.0],
        [1.0, 1.0],
        [0.0, 1.0, 1.0, 0.0],
        0xe4eaee,
        0xe4eaee,
        0xe4eaee,
        0x5a4a9a,
        "specialized",
    ),
    look(
        "dolphin",
        [1.0, 1.0, 1.0, 1.0],
        [1.0, 1.0],
        [0.0, 1.0, 1.0, 0.0],
        0x2a2e36,
        0x9a9ea4,
        0xeeeeea,
        0x2a2e36,
        "specialized",
    ),
];
pub fn fish_look(key: &str) -> Option<&'static FishLook> {
    FISH_LOOK.iter().find(|l| l.key == key)
}

pub const PATTERN_WIDTH: usize = 128;
pub const PATTERN_ROWS: usize = 32;
const TAU: f64 = std::f64::consts::PI * 2.0;

#[inline]
fn clamp(v: f64) -> f64 {
    jsmath::max(0.0, jsmath::min(1.0, v))
}
#[inline]
fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let t = clamp((v - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn band(x: f64, centre: f64, half: f64, feather: f64) -> f64 {
    1.0 - smooth(half - feather, half + feather, (x - centre).abs())
}
#[inline]
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
#[inline]
fn linear(v: f64) -> f64 {
    if v <= 0.04045 { v / 12.92 } else { pow((v + 0.055) / 1.055, 2.4) }
}
/// `rgb(hex)`: sRGB bytes to linear.
pub fn rgb(hex: u32) -> [f64; 3] {
    [
        linear(((hex >> 16) & 255) as f64 / 255.0),
        linear(((hex >> 8) & 255) as f64 / 255.0),
        linear((hex & 255) as f64 / 255.0),
    ]
}

/// `fishPigment(key, s, tone)`: the linear-RGB pigment at (s, tone). Panics on an unknown key (the JS throws).
pub fn fish_pigment(key: &str, s: f64, tone: f64) -> [f64; 3] {
    let l = fish_look(key).unwrap_or_else(|| panic!("Unknown fish appearance: {key}"));
    let (back, side, belly) = (rgb(l.back), rgb(l.side), rgb(l.belly));
    let (ink, gold, scale, eye) = (rgb(0x17252b), rgb(0xa39259), rgb(0x79715b), rgb(0x11191b));
    let s = clamp(s);
    let tone = clamp(tone);
    let mut c =
        if tone > 0.5 { mix(side, back, smooth(0.62, 0.92, tone)) } else { mix(belly, side, smooth(0.18, 0.46, tone)) };
    let trunk = smooth(0.16, 0.23, s) * (1.0 - smooth(0.79, 0.86, s));
    let flank = smooth(0.27, 0.4, tone) * (1.0 - smooth(0.79, 0.9, tone));
    let mut mark = 0.0;
    match l.pattern {
        "flank-spots" => {
            // pilchard: a quiet row of spots, not the bars of a mackerel
            let dx = (((s - 0.25) * 10.5 + 100.0) % 1.0 - 0.5).abs();
            mark = (1.0 - smooth(0.72, 1.15, hypot2(dx / 0.17, (tone - 0.64) / 0.055))) * trunk * 0.62;
        }
        "wavy-dorsal-bars" => {
            let wave = sin(s * TAU * 29.0 + 1.8 * sin(tone * 19.0) + 0.8 * sin(s * 24.0));
            mark = smooth(0.2, 0.65, wave) * smooth(0.59, 0.68, tone) * trunk * 0.86;
            mark = jsmath::max(mark, band(tone, 0.565, 0.016, 0.008) * trunk * 0.45);
        }
        "longitudinal-lines" => {
            let lines = smooth(0.48, 0.82, cos(tone * TAU * 8.0));
            mark = lines * trunk * flank * 0.48;
        }
        "amber-flank-band" => {
            c = mix(c, gold, band(tone, 0.56, 0.045, 0.02) * trunk * 0.8);
            mark = band(tone, 0.62 + (1.0 - s) * 0.8, 0.045, 0.016) * smooth(0.64, 0.73, s) * 0.7;
        }
        "oblique-dorsal-bars" => {
            mark = smooth(0.35, 0.75, sin((s * 15.0 - tone * 2.2) * TAU)) * smooth(0.60, 0.68, tone) * trunk * 0.88;
        }
        "two-black-bands" => {
            mark = jsmath::max(band(s, 0.745, 0.055, 0.008) * smooth(0.2, 0.36, tone), band(s, 0.205, 0.055, 0.008))
                * 0.94;
            // faint warm flank lines remain subordinate to the two diagnostic black bands
            c = mix(c, gold, smooth(0.66, 0.93, cos(tone * TAU * 8.0)) * trunk * flank * 0.16);
        }
        "light-scale-centres" => {
            // adult Chromis chromis, not the bright-blue juvenile or a tropical damselfish
            let row = (tone * 9.0).floor();
            let x = (s * 22.0 + (row % 2.0) * 0.5) % 1.0 - 0.5;
            let y = tone * 9.0 % 1.0 - 0.5;
            let centre = 1.0 - smooth(0.35, 0.9, hypot2(x / 0.45, y / 0.46));
            c = mix(c, scale, centre * trunk * flank * 0.55);
        }
        _ => {} // the flying fish and the sandbar shark: restrained countershading
    }
    c = mix(c, ink, mark);
    if l.pattern != "specialized" {
        // a small gill boundary and the eye live in the texture
        let gill = band(s, 0.805 + 0.02 * cos(tone * 5.0), 0.006, 0.004)
            * smooth(0.32, 0.43, tone)
            * (1.0 - smooth(0.7, 0.78, tone));
        c = mix(c, ink, gill * 0.38);
        let e = hypot2((s - 0.913) / 0.022, (tone - 0.625) / 0.055);
        c = mix(c, belly, (1.0 - smooth(0.9, 1.35, e)) * 0.55);
        c = mix(c, eye, 1.0 - smooth(0.62, 0.95, e));
    }
    c
}

/// `makeFishPatternAtlas(keys)`: the RGBA8 atlas (128 wide, 32 rows per species in `keys`' order).
pub fn make_fish_pattern_atlas(keys: &[&str]) -> (Vec<u8>, usize, usize) {
    let (width, height) = (PATTERN_WIDTH, PATTERN_ROWS * keys.len());
    let mut data = vec![0u8; width * height * 4];
    for (species, key) in keys.iter().enumerate() {
        for y in 0..PATTERN_ROWS {
            for x in 0..width {
                let color = fish_pigment(key, x as f64 / (width - 1) as f64, y as f64 / (PATTERN_ROWS - 1) as f64);
                let j = ((species * PATTERN_ROWS + y) * width + x) * 4;
                for ch in 0..3 {
                    data[j + ch] = jsmath::round(clamp(color[ch]) * 255.0) as u8;
                }
                data[j + 3] = 255;
            }
        }
    }
    (data, width, height)
}
