//! `game/js/world/kit.js`: the lived-in world's geometry builder (flat-shaded triangles with per-vertex colours, built
//! into plain arrays, no THREE), with the palette helpers (`col`, `shade`, `mixc`, `surf`) and the surface classes of
//! `game/js/renderkit/surfclass.js` it tags triangles with.
//!
//! Ported expression by expression. Module state kept as the JS keeps it: `col`'s cache, keyed by `hex * 7 + k` (two
//! different (hex, k) pairs with the same key share an entry, as in the JS), primed with `GRIME` at load.

use ngc_core::jsmath as m;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

// ------------------------------------------------------------------------------------------------ surfclass.js

/// `SURF`: the surface classes.
#[allow(non_snake_case)]
pub mod SURF {
    pub const GENERIC: i32 = 0;
    pub const PLASTER: i32 = 1;
    pub const CONCRETE: i32 = 2;
    pub const BAG: i32 = 3;
    pub const TARMAC: i32 = 4;
    pub const METAL: i32 = 5;
    pub const WOOD: i32 = 6;
    pub const BRICK: i32 = 7;
    pub const TILE: i32 = 8;
    pub const SLATE: i32 = 9;
    pub const CORRUGATED: i32 = 10;
    pub const EARTH: i32 = 11;
    pub const STONE: i32 = 12;
    pub const PLAIN: i32 = 13;
    pub const CANVAS: i32 = 14;
    pub const TURF: i32 = 15;
    pub const MARKING: i32 = 16;
    pub const GLASS: i32 = 17;

    /// `SURF[name]` (kit.surf takes a class name or number).
    pub fn by_name(name: &str) -> Option<i32> {
        Some(match name {
            "GENERIC" => GENERIC,
            "PLASTER" => PLASTER,
            "CONCRETE" => CONCRETE,
            "BAG" => BAG,
            "TARMAC" => TARMAC,
            "METAL" => METAL,
            "WOOD" => WOOD,
            "BRICK" => BRICK,
            "TILE" => TILE,
            "SLATE" => SLATE,
            "CORRUGATED" => CORRUGATED,
            "EARTH" => EARTH,
            "STONE" => STONE,
            "PLAIN" => PLAIN,
            "CANVAS" => CANVAS,
            "TURF" => TURF,
            "MARKING" => MARKING,
            "GLASS" => GLASS,
            _ => return None,
        })
    }
}

/// surfclass.js's table: (class, palette colours), in its order (the first class listed for a colour wins).
#[rustfmt::skip]
const SURF_TABLE: &[(i32, &[u32])] = &[
    (SURF::PLASTER, &[0xe9e5da, 0xe8e0c8, 0xe6d6a8, 0xdcc0a8, 0xc9d3d6, 0xb4ada0, 0xd8d2c4, 0xefe9de, 0xd9c79a, 0xe8dfc0, 0xc9c0a8, 0xe8e6e0, 0xf0eee8, 0xc8c4b0]),
    (SURF::STONE, &[0x8f897c, 0x7d786d, 0x9a9384, 0xa59d8a, 0x8d887c]),
    (SURF::BRICK, &[0x9a523e, 0x86463a, 0xa0624a, 0x7a4a3a]),
    (SURF::SLATE, &[0x4b515b, 0x3d424a, 0x575d66, 0x6a6a6a]),
    (SURF::TILE, &[0xa3553b, 0x8e4a33, 0x6b4330, 0x5c5048, 0x7a3a2a]),
    (SURF::GLASS, &[0x2b3846, 0x3d4e5c]),
    (SURF::PLAIN, &[0x3a4a50, 0x1c1c1e, 0x18191a, 0xf0eccc]),
    (SURF::WOOD, &[0x6b5038, 0x8a6a48, 0x8a6a3a, 0x5a4632, 0x7a6248]),
    (SURF::METAL, &[0x7c8186, 0x7a4a32, 0x6c7276, 0x9aa0a6, 0x4b5320, 0x5d6532, 0x2a2c2e, 0x8a2a1a]),
    (SURF::CONCRETE, &[0x9a958a, 0xa8a49a, 0x8e8b84, 0x9a978e, 0x86847c, 0x8a857a, 0x76736c, 0x8a8780, 0x5a5852, 0x8c8a84]),
    (SURF::TARMAC, &[0x3e3f42, 0x4c4d50, 0x56575a, 0x5e5c5a]),
    (SURF::MARKING, &[0xe8e6dc, 0xd8b84a]),
    (SURF::EARTH, &[0x6a6644, 0x8a7356, 0x6e6a52, 0x7a6a52, 0x6e5038, 0x5e4330]),
    (SURF::TURF, &[0x55753a]),
    (SURF::BAG, &[0x9c9070, 0x8a8064, 0xb8a678, 0xa89668]),
    (SURF::CANVAS, &[0x5a5a38, 0x55553a, 0x3e4a2a, 0x5a5034]),
    (SURF::CORRUGATED, &[0x8e9398, 0x7d4a36, 0x8d9296, 0x6f7478]),
    (SURF::GLASS, &[0x1f2a33, 0x27323a, 0x6e6458, 0x7a4e3c, 0x8e8670, 0x56604e, 0x9a9890, 0x5c4a6a, 0x3b4046]),
];

/// `SURF_HEX.get(hex)`: a palette colour's surface class.
pub fn surf_hex(hex: u32) -> Option<i32> {
    static MAP: LazyLock<HashMap<u32, i32>> = LazyLock::new(|| {
        let mut m = HashMap::new();
        for (cls, hexes) in SURF_TABLE {
            for &h in *hexes {
                m.entry(h).or_insert(*cls);
            }
        }
        m
    });
    MAP.get(&hex).copied()
}

// ------------------------------------------------------------------------------------------------ colours

/// A kit colour: linear `[r, g, b]` and its surface class `.s`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Col {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub s: i32,
}

impl Col {
    pub fn rgb(&self) -> [f64; 3] {
        [self.r, self.g, self.b]
    }
}

/// `lin(c)`: an sRGB byte to linear.
fn lin(c: f64) -> f64 {
    let c = c / 255.0;
    if c <= 0.04045 { c / 12.92 } else { m::pow((c + 0.055) / 1.055, 2.4) }
}

fn compute_col(hex: u32, k: f64) -> Col {
    let h = hex as i32;
    Col {
        r: lin(((h >> 16) & 255) as f64) * k,
        g: lin(((h >> 8) & 255) as f64) * k,
        b: lin((h & 255) as f64) * k,
        s: surf_hex(hex).unwrap_or(0),
    }
}

static COL_CACHE: LazyLock<Mutex<HashMap<u64, Col>>> = LazyLock::new(|| {
    // GRIME = col(0x3e3628) runs at module load: its entry is the first in the cache
    let mut m = HashMap::new();
    m.insert((0x3e3628 as f64 * 7.0 + 1.0).to_bits(), compute_col(0x3e3628, 1.0));
    Mutex::new(m)
});

/// `col(hex, k = 1)`: sRGB hex to linear, times `k`, cached by `hex * 7 + k`.
pub fn col(hex: u32, k: f64) -> Col {
    let key = (hex as f64 * 7.0 + k).to_bits();
    let mut c = COL_CACHE.lock().unwrap();
    *c.entry(key).or_insert_with(|| compute_col(hex, k))
}

/// `shade(c, k)`.
pub fn shade(c: Col, k: f64) -> Col {
    Col { r: c.r * k, g: c.g * k, b: c.b * k, s: c.s }
}

/// `mixc(a, b, t)`.
pub fn mixc(a: Col, b: Col, t: f64) -> Col {
    Col {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        s: if t < 0.5 { a.s } else { b.s },
    }
}

/// `surf(c, s)` with a class number (use [`SURF::by_name`] for a name).
pub fn surf(c: Col, s: i32) -> Col {
    Col { s, ..c }
}

fn grime() -> Col {
    col(0x3e3628, 1.0)
}

// ------------------------------------------------------------------------------------------------ Geo

/// `this.wx`: the weathering applied to what is built next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    pub y0: f64,
    pub h: f64,
    pub k: f64,
    pub vary: f64,
}

/// `build()`'s result.
#[derive(Clone, Debug, PartialEq)]
pub struct GeoBuild {
    pub pos: Vec<f32>,
    /// normalised Int8 normals (per triangle)
    pub nrm: Vec<i8>,
    /// sqrt of the linear colour, normalised Uint8
    pub col: Vec<u8>,
    /// two bytes a vertex: the surface class, the baked occlusion
    pub srf: Vec<u8>,
    pub tris: usize,
}

type P3 = [f64; 3];

/// `class Geo`.
#[derive(Clone, Debug)]
pub struct Geo {
    pub p: Vec<f64>,
    pub c: Vec<f64>,
    pub sc: Vec<i32>,
    pub ao: Vec<f64>,
    pub aok: f64,
    pub m: [f64; 12],
    pub stack: Vec<[f64; 12]>,
    pub tris: usize,
    pub wx: Option<Weather>,
    /// a detail-range Geo arch.js draws fine trim into
    pub trim: Option<Box<Geo>>,
}

impl Default for Geo {
    fn default() -> Self {
        Geo::new()
    }
}

impl Geo {
    pub fn new() -> Self {
        Geo {
            p: Vec::new(),
            c: Vec::new(),
            sc: Vec::new(),
            ao: Vec::new(),
            aok: 0.3,
            m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            stack: Vec::new(),
            tris: 0,
            wx: None,
            trim: None,
        }
    }

    /// `push(x, y, z, yaw, pitch, roll, s)`: R = Ry(yaw) * Rx(pitch) * Rz(roll), scaled, then translated.
    pub fn push(&mut self, x: f64, y: f64, z: f64, yaw: f64, pitch: f64, roll: f64, s: f64) -> &mut Self {
        self.stack.push(self.m);
        let (cy, sy, cp, sp, cr, sr) =
            (m::cos(yaw), m::sin(yaw), m::cos(pitch), m::sin(pitch), m::cos(roll), m::sin(roll));
        let r00 = cy * cr + sy * sp * sr;
        let r01 = -cy * sr + sy * sp * cr;
        let r02 = sy * cp;
        let r10 = cp * sr;
        let r11 = cp * cr;
        let r12 = -sp;
        let r20 = -sy * cr + cy * sp * sr;
        let r21 = sy * sr + cy * sp * cr;
        let r22 = cy * cp;
        let a = self.m;
        let l = [r00 * s, r01 * s, r02 * s, r10 * s, r11 * s, r12 * s, r20 * s, r21 * s, r22 * s, x, y, z];
        self.m = [
            a[0] * l[0] + a[1] * l[3] + a[2] * l[6],
            a[0] * l[1] + a[1] * l[4] + a[2] * l[7],
            a[0] * l[2] + a[1] * l[5] + a[2] * l[8],
            a[3] * l[0] + a[4] * l[3] + a[5] * l[6],
            a[3] * l[1] + a[4] * l[4] + a[5] * l[7],
            a[3] * l[2] + a[4] * l[5] + a[5] * l[8],
            a[6] * l[0] + a[7] * l[3] + a[8] * l[6],
            a[6] * l[1] + a[7] * l[4] + a[8] * l[7],
            a[6] * l[2] + a[7] * l[5] + a[8] * l[8],
            a[0] * x + a[1] * y + a[2] * z + a[9],
            a[3] * x + a[4] * y + a[5] * z + a[10],
            a[6] * x + a[7] * y + a[8] * z + a[11],
        ];
        self
    }

    /// `push(x, y, z)` (no rotation, unit scale).
    pub fn push_t(&mut self, x: f64, y: f64, z: f64) -> &mut Self {
        self.push(x, y, z, 0.0, 0.0, 0.0, 1.0)
    }

    /// `pop()`.
    pub fn pop(&mut self) -> &mut Self {
        self.m = self.stack.pop().expect("Geo.pop without a push");
        self
    }

    /// `at(x, y, z)`: the world position of a local point.
    pub fn at(&self, x: f64, y: f64, z: f64) -> P3 {
        let m = &self.m;
        [
            m[0] * x + m[1] * y + m[2] * z + m[9],
            m[3] * x + m[4] * y + m[5] * z + m[10],
            m[6] * x + m[7] * y + m[8] * z + m[11],
        ]
    }

    fn at3(&self, a: P3) -> P3 {
        self.at(a[0], a[1], a[2])
    }

    /// `triW(a, b, c, color)`: a world-space triangle (with the weathering when on).
    pub fn tri_w(&mut self, a: P3, b: P3, c: P3, color: Col) {
        self.p.extend_from_slice(&[a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]]);
        self.tris += 1;
        self.sc.push(color.s);
        self.ao.extend_from_slice(&[0.0, 0.0, 0.0]);
        let Some(w) = self.wx else {
            for _ in 0..3 {
                self.c.extend_from_slice(&[color.r, color.g, color.b]);
            }
            return;
        };
        let (mut r, mut g, mut bl) = (color.r, color.g, color.b);
        if w.vary != 0.0 && !w.vary.is_nan() {
            let h = m::sin(a[0] * 12.9898 + a[2] * 78.233 + a[1] * 37.719) * 43758.5453;
            let k = 1.0 + w.vary * ((h - h.floor()) - 0.5);
            r *= k;
            g *= k;
            bl *= k;
        }
        let gr = grime();
        for v in [a, b, c] {
            let t = (v[1] - w.y0) / w.h;
            if t >= 1.0 || t < -6.0 {
                self.c.extend_from_slice(&[r, g, bl]);
                continue;
            }
            let mm = w.k * (1.0 - m::max(0.0, t));
            self.c.extend_from_slice(&[r + (gr.r - r) * mm, g + (gr.g - g) * mm, bl + (gr.b - bl) * mm]);
        }
    }

    /// `weatherAll(y0, h = 1, k = 0.3, vary = 0.06)`: the weathering over everything already built.
    pub fn weather_all(&mut self, y0: f64, h: f64, k: f64, vary: f64) -> &mut Self {
        let gr = grime().rgb();
        let mut t = 0;
        while t < self.p.len() {
            let mut kv = 1.0;
            if vary != 0.0 && !vary.is_nan() {
                let hh = m::sin(self.p[t] * 12.9898 + self.p[t + 2] * 78.233 + self.p[t + 1] * 37.719) * 43758.5453;
                kv = 1.0 + vary * ((hh - hh.floor()) - 0.5);
            }
            for v in 0..3 {
                let o = t + v * 3;
                let tt = (self.p[o + 1] - y0) / h;
                let mm = if tt >= 1.0 { 0.0 } else { k * (1.0 - m::max(0.0, tt)) };
                for q in 0..3 {
                    let c0 = self.c[o + q] * kv;
                    self.c[o + q] = c0 + (gr[q] - c0) * mm;
                }
            }
            t += 9;
        }
        self
    }

    /// `weather(y0, h = 1, k = 0.32, vary = 0.07)`.
    pub fn weather(&mut self, y0: f64, h: f64, k: f64, vary: f64) -> &mut Self {
        self.wx = Some(Weather { y0, h, k, vary });
        self
    }

    /// `unweather()`.
    pub fn unweather(&mut self) -> &mut Self {
        self.wx = None;
        self
    }

    /// `tri(a, b, c, color)`: a triangle in the local frame.
    pub fn tri(&mut self, a: P3, b: P3, c: P3, color: Col) {
        let (a, b, c) = (self.at3(a), self.at3(b), self.at3(c));
        self.tri_w(a, b, c, color);
    }

    /// `quad(a, b, c, d, color)`: (a b c) (a c d) in the local frame.
    pub fn quad(&mut self, a: P3, b: P3, c: P3, d: P3, color: Col) {
        let (a, b, c, d) = (self.at3(a), self.at3(b), self.at3(c), self.at3(d));
        self.tri_w(a, b, c, color);
        self.tri_w(a, c, d, color);
    }

    /// `quadW(A, B, C, D, color)`.
    pub fn quad_w(&mut self, a: P3, b: P3, c: P3, d: P3, color: Col) {
        self.tri_w(a, b, c, color);
        self.tri_w(a, c, d, color);
    }

    /// `faceW(A, B, C, D, color, dx = 0, dy = 1, dz = 0)`: a world quad wound to face (dx, dy, dz).
    pub fn face_w(&mut self, a: P3, b: P3, c: P3, d: P3, color: Col, dx: f64, dy: f64, dz: f64) {
        let (e1x, e1y, e1z) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let (e2x, e2y, e2z) = (c[0] - a[0], c[1] - a[1], c[2] - a[2]);
        let nx = e1y * e2z - e1z * e2y;
        let ny = e1z * e2x - e1x * e2z;
        let nz = e1x * e2y - e1y * e2x;
        if nx * dx + ny * dy + nz * dz >= 0.0 {
            self.quad_w(a, b, c, d, color);
        } else {
            self.quad_w(d, c, b, a, color);
        }
    }

    /// `upW(A, B, C, D, color)`.
    pub fn up_w(&mut self, a: P3, b: P3, c: P3, d: P3, color: Col) {
        self.face_w(a, b, c, d, color, 0.0, 1.0, 0.0);
    }

    /// `box(x, y0, z, w, h, d, color, skip = 1, topColor)`: skip bits 1 bottom, 2 top, 4 -z, 8 +z, 16 -x, 32 +x.
    pub fn box_(
        &mut self,
        x: f64,
        y0: f64,
        z: f64,
        w: f64,
        h: f64,
        d: f64,
        color: Col,
        skip: u32,
        top_color: Option<Col>,
    ) -> &mut Self {
        let (x0, x1, y1, z0, z1) = (x - w / 2.0, x + w / 2.0, y0 + h, z - d / 2.0, z + d / 2.0);
        if skip & 2 == 0 {
            self.quad([x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0], top_color.unwrap_or(color));
        }
        if skip & 1 == 0 {
            self.quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], color);
        }
        if skip & 8 == 0 {
            self.quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1], color);
            self.ao_side(h);
        }
        if skip & 4 == 0 {
            self.quad([x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0], color);
            self.ao_side(h);
        }
        if skip & 32 == 0 {
            self.quad([x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], color);
            self.ao_side(h);
        }
        if skip & 16 == 0 {
            self.quad([x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], color);
            self.ao_side(h);
        }
        self
    }

    /// `aoOn(k = 0.3)`.
    pub fn ao_on(&mut self, k: f64) -> &mut Self {
        self.aok = k;
        self
    }

    /// `_ao(h)`: occlusion on the two bottom corners of the box side just drawn.
    pub fn ao_side(&mut self, h: f64) {
        let k = self.aok;
        if k == 0.0 || k.is_nan() {
            return;
        }
        let mm = m::round(
            255.0
                * k
                * if h < 0.6 {
                    1.0
                } else if h < 1.6 {
                    0.75
                } else {
                    0.5
                },
        );
        let o = self.ao.len() - 6;
        let v = m::max(self.ao[o], mm);
        self.ao[o + 3] = v;
        self.ao[o + 1] = v;
        self.ao[o] = v;
    }

    /// `gable(x, y0, z, w, d, h, roofC, gableC, o = 0.35)`.
    pub fn gable(
        &mut self,
        x: f64,
        y0: f64,
        z: f64,
        w: f64,
        d: f64,
        h: f64,
        roof_c: Col,
        gable_c: Option<Col>,
        o: f64,
    ) -> &mut Self {
        let (x0, x1, z0, z1) = (x - w / 2.0 - o, x + w / 2.0 + o, z - d / 2.0 - o, z + d / 2.0 + o);
        let yr = y0 + h;
        let ye = y0 - o * h / (d / 2.0);
        self.quad([x0, ye, z1], [x1, ye, z1], [x1, yr, z], [x0, yr, z], roof_c);
        self.quad([x1, ye, z0], [x0, ye, z0], [x0, yr, z], [x1, yr, z], roof_c);
        let ys = ye - 0.12;
        let sc = shade(roof_c, 0.55);
        let (gx0, gx1) = (x - w / 2.0, x + w / 2.0);
        let sof = |g: &mut Geo, xa: f64, xb: f64, za: f64, zb: f64| {
            if xb - xa > 1e-3 && zb - za > 1e-3 {
                g.quad([xa, ys, zb], [xa, ys, za], [xb, ys, za], [xb, ys, zb], sc);
            }
        };
        sof(self, x0, x1, z1 - o, z1);
        sof(self, x0, x1, z0, z0 + o);
        sof(self, x0, gx0, z0 + o, z1 - o);
        sof(self, gx1, x1, z0 + o, z1 - o);
        if let Some(gc) = gable_c {
            let (gx0, gx1) = (x - w / 2.0, x + w / 2.0);
            self.tri([gx1, y0, z + d / 2.0], [gx1, y0, z - d / 2.0], [gx1, yr - 0.02, z], gc);
            self.tri([gx0, y0, z - d / 2.0], [gx0, y0, z + d / 2.0], [gx0, yr - 0.02, z], gc);
        }
        self
    }

    /// `hip(x, y0, z, w, d, h, roofC, o = 0.35)`.
    pub fn hip(&mut self, x: f64, y0: f64, z: f64, w: f64, d: f64, h: f64, roof_c: Col, o: f64) -> &mut Self {
        let (x0, x1, z0, z1) = (x - w / 2.0 - o, x + w / 2.0 + o, z - d / 2.0 - o, z + d / 2.0 + o);
        let yr = y0 + h;
        let ye = y0 - o * 0.5;
        let rh = m::max(0.0, (w - d) / 2.0);
        let ra = [x - rh, yr, z];
        let rb = [x + rh, yr, z];
        self.quad([x0, ye, z1], [x1, ye, z1], rb, ra, roof_c);
        self.quad([x1, ye, z0], [x0, ye, z0], ra, rb, roof_c);
        self.tri([x1, ye, z1], [x1, ye, z0], rb, shade(roof_c, 0.92));
        self.tri([x0, ye, z0], [x0, ye, z1], ra, shade(roof_c, 0.92));
        self
    }

    /// `pyramid(x, y0, z, w, d, h, color)`.
    pub fn pyramid(&mut self, x: f64, y0: f64, z: f64, w: f64, d: f64, h: f64, color: Col) -> &mut Self {
        let a = [x - w / 2.0, y0, z - d / 2.0];
        let b = [x + w / 2.0, y0, z - d / 2.0];
        let c = [x + w / 2.0, y0, z + d / 2.0];
        let e = [x - w / 2.0, y0, z + d / 2.0];
        let t = [x, y0 + h, z];
        self.tri(e, c, t, color);
        self.tri(c, b, t, color);
        self.tri(b, a, t, color);
        self.tri(a, e, t, color);
        self
    }

    /// `cyl(x, y0, z, r, h, seg, color, caps = 2, r1 = r, capC)`: caps bit 1 bottom, 2 top.
    pub fn cyl(
        &mut self,
        x: f64,
        y0: f64,
        z: f64,
        r: f64,
        h: f64,
        seg: usize,
        color: Col,
        caps: u32,
        r1: f64,
        cap_c: Option<Col>,
    ) -> &mut Self {
        let segf = seg as f64;
        for i in 0..seg {
            let a0 = i as f64 / segf * std::f64::consts::PI * 2.0;
            let a1 = (i + 1) as f64 / segf * std::f64::consts::PI * 2.0;
            let (c0, s0, c1, s1) = (m::cos(a0), m::sin(a0), m::cos(a1), m::sin(a1));
            self.quad(
                [x + c0 * r, y0, z - s0 * r],
                [x + c1 * r, y0, z - s1 * r],
                [x + c1 * r1, y0 + h, z - s1 * r1],
                [x + c0 * r1, y0 + h, z - s0 * r1],
                color,
            );
            if caps & 2 != 0 && r1 > 0.0 {
                self.tri(
                    [x, y0 + h, z],
                    [x + c0 * r1, y0 + h, z - s0 * r1],
                    [x + c1 * r1, y0 + h, z - s1 * r1],
                    cap_c.unwrap_or(color),
                );
            }
            if caps & 1 != 0 {
                self.tri(
                    [x, y0, z],
                    [x + c1 * r, y0, z - s1 * r],
                    [x + c0 * r, y0, z - s0 * r],
                    cap_c.unwrap_or(color),
                );
            }
        }
        self
    }

    /// `cylX(x, y, z, r, len, seg, color, capC)`: a horizontal cylinder along local x.
    pub fn cyl_x(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        r: f64,
        len: f64,
        seg: usize,
        color: Col,
        cap_c: Option<Col>,
    ) -> &mut Self {
        self.push(x, y, z, 0.0, 0.0, -std::f64::consts::PI / 2.0, 1.0);
        self.cyl(0.0, -len / 2.0, 0.0, r, len, seg, color, 3, r, cap_c);
        self.pop();
        self
    }

    /// `blob(x, y, z, rx, ry, rz, color, color2)`: a low-poly lump (tree crowns, bushes).
    pub fn blob(
        &mut self,
        x: f64,
        y: f64,
        z: f64,
        rx: f64,
        ry: f64,
        rz: f64,
        color: Col,
        color2: Option<Col>,
    ) -> &mut Self {
        let n = 7;
        let nf = n as f64;
        let pi = std::f64::consts::PI;
        let t = [x, y + ry, z];
        let b = [x, y - ry * 0.75, z];
        let c2 = color2.unwrap_or(color);
        let top = shade(color, 1.12);
        let under = shade(color, 0.62);
        let (mut up, mut mid) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let a = i as f64 / nf * pi * 2.0;
            let a2 = a + pi / nf;
            let wob = 1.0 + 0.12 * m::sin(i as f64 * 2.7 + x);
            up.push([x + m::cos(a) * rx * 0.72 * wob, y + ry * 0.5, z + m::sin(a) * rz * 0.72 * wob]);
            mid.push([x + m::cos(a2) * rx * wob, y - ry * 0.12, z + m::sin(a2) * rz * wob]);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            self.tri(up[j], up[i], t, top);
            self.tri(up[i], up[j], mid[i], if i % 2 == 1 { color } else { c2 });
            self.tri(mid[i], up[j], mid[j], if i % 2 == 1 { c2 } else { color });
            self.tri(mid[j], b, mid[i], under);
        }
        self
    }

    /// `strut(a, b, w, color)`: a square-section bar between two local points.
    pub fn strut(&mut self, a: P3, b: P3, w: f64, color: Col) -> &mut Self {
        let (dx, dy, dz) = (b[0] - a[0], b[1] - a[1], b[2] - a[2]);
        let l = m::hypot3(dx, dy, dz);
        if l < 1e-4 {
            return self;
        }
        let yaw = m::atan2(-dz, dx);
        let pitch = 0.0;
        let roll = m::atan2(dy, m::hypot2(dx, dz)) - std::f64::consts::PI / 2.0;
        self.push(a[0], a[1], a[2], yaw, pitch, roll, 1.0);
        self.box_(0.0, 0.0, 0.0, w, l, w, color, 3, None);
        self.pop();
        self
    }

    /// `count`: vertices so far.
    pub fn count(&self) -> usize {
        self.p.len() / 3
    }

    /// `build()`.
    pub fn build(&self) -> GeoBuild {
        let n = self.p.len() / 3;
        let pos: Vec<f32> = self.p.iter().map(|&v| v as f32).collect();
        let mut nrm = vec![0i8; n * 3];
        let mut col_a = vec![0u8; n * 3];
        let mut t = 0;
        while t < n {
            let o = t * 3;
            let g = |k: usize| pos[k] as f64;
            let (ax, ay, az) = (g(o + 3) - g(o), g(o + 4) - g(o + 1), g(o + 5) - g(o + 2));
            let (bx, by, bz) = (g(o + 6) - g(o), g(o + 7) - g(o + 1), g(o + 8) - g(o + 2));
            let mut nx = ay * bz - az * by;
            let mut ny = az * bx - ax * bz;
            let mut nz = ax * by - ay * bx;
            let l = m::hypot3(nx, ny, nz);
            let l = if l == 0.0 || l.is_nan() { 1.0 } else { l };
            nx /= l;
            ny /= l;
            nz /= l;
            for k in 0..3 {
                nrm[o + k * 3] = m::to_int32(m::round(nx * 127.0)) as i8;
                nrm[o + k * 3 + 1] = m::to_int32(m::round(ny * 127.0)) as i8;
                nrm[o + k * 3 + 2] = m::to_int32(m::round(nz * 127.0)) as i8;
            }
            t += 3;
        }
        for i in 0..n * 3 {
            col_a[i] = m::to_uint32(m::max(0.0, m::min(255.0, m::round(self.c[i].sqrt() * 255.0)))) as u8;
        }
        let mut srf = vec![0u8; n * 2];
        for v in 0..n {
            srf[v * 2] = m::to_uint32(self.sc[v / 3] as f64) as u8;
            srf[v * 2 + 1] = m::to_uint32(self.ao[v]) as u8;
        }
        GeoBuild { pos, nrm, col: col_a, srf, tris: self.tris }
    }
}
