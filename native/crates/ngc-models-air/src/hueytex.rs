//! `game/js/hueyhifi.js` `buildTextures`: the hi-fi UH-1H's skin textures, baked per texel from the 3D surface point
//! (paint with per-panel tone, sun fade, belly grime, panel lines, rivet rows, oil and hydraulic streaks, exhaust soot,
//! worn paint, the 1980 Army stencils, the window and door cut-outs as an alpha-tested signed-distance ramp) with
//! `crate::hueygeo` `bake` / `vnoise` / `fbm` / `hash2` / `glyphs`. The bytes are the JS's (tests/hueytex.rs).
//!
//! Five bakes, each a colour map (sRGB RGBA) and an aux map (R bump height, G roughness multiplier):
//! `huey.skin` (the fuselage in arc-length space, 1024 R x 512 R), `huey.dog` (the doghouse, 512 R x 256 R),
//! `huey.fin` (the vertical fin, both sides, 256 R square), `huey.door` (the sliding cargo door, 256 R square),
//! `huey.glassMask` (the windows' alpha mask in aux G, 512 R x 256 R); R = 1.5 on the desktop, 1 in XR.
//!
//! The JS bakes them once per process (`TEX`, shared by every LOD and every Huey; the first build's `xr` wins):
//! [`huey_textures`] keeps that cache, [`bake_huey_textures`] bakes without it.
//!
//! The stencilled lettering ("U.S. ARMY", the data block, FUEL, NO STEP, the serial, GROUND HERE, STEP, RESCUE) is
//! sampled from text a 2D canvas draws (hueygeo.js `glyphs`). That drawing is the font rasteriser's, not pixel
//! arithmetic: [`HueyGlyphs`] takes the canvas alpha planes when the program has them ([`GLYPH_TEXT`] says what to
//! draw) and otherwise samples nothing, as the JS does without a `document` (under Node).

use crate::hueygeo::{self as h, Bake, BodySurface, Glyphs, TAU, Texel, clamp, fbm, hash2, mix, sstep, vnoise};
use crate::hueyhifi::{DOORWAY_HY, DOORWAY_HZ, DOORWAY_Y, DOORWAY_Z, HP_WIN, PDOOR, hole_sdf};
use ngc_core::jsmath as m;
use ngc_geo::model::Texture;
use std::f64::consts::PI;
use std::sync::OnceLock;

/// FS 34087 olive drab, lusterless (sRGB).
const OD: [f64; 3] = [80.0, 84.0, 52.0];
const SOOT: [f64; 3] = [34.0, 33.0, 30.0];
const OIL: [f64; 3] = [42.0, 37.0, 28.0];
/// Worn-through primer / metal, dulled.
const BARE: [f64; 3] = [104.0, 104.0, 96.0];
const STENCIL: [f64; 3] = [24.0, 24.0, 21.0];

/// `lerp3(o, c, t)`.
#[inline]
fn lerp3(o: &mut Texel, c: [f64; 3], t: f64) {
    o.r += (c[0] - o.r) * t;
    o.g += (c[1] - o.g) * t;
    o.b += (c[2] - o.b) * t;
}

/// `lineMask(d, w)`.
#[inline]
fn line_mask(d: f64, w: f64) -> f64 {
    1.0 - sstep(w * 0.5, w, d.abs())
}

/// `isGlass(z, y, c)`: a cut-out that is glazed (everything but the cargo doorway).
fn is_glass(z: f64, _y: f64, c: f64) -> bool {
    !(z > DOORWAY_Z - DOORWAY_HZ - 0.05 && z < DOORWAY_Z + DOORWAY_HZ + 0.05 && c.abs() < 0.95)
}

/// `((x / p) % 1 + 1) % 1`: the fractional position in a period.
#[inline]
fn frac(x: f64, p: f64) -> f64 {
    ((x / p) % 1.0 + 1.0) % 1.0
}

// ------------------------------------------------------------------------------------------------ the lettering

/// One `glyphs(...)` call of `buildTextures`: what the canvas draws (white, `textBaseline` middle; centred at W / 2,
/// or left-aligned at x 4; line i centred at y = H (i + 0.5) / lines).
#[derive(Clone, Copy, Debug)]
pub struct GlyphText {
    pub key: &'static str,
    pub lines: &'static [&'static str],
    pub font: &'static str,
    pub w: usize,
    pub h: usize,
    /// `center` or `left`.
    pub align: &'static str,
}

const FONT: &str = "\"Liberation Sans\", sans-serif";

/// The eight stencils, in the order `buildTextures` makes them.
pub const GLYPH_TEXT: [GlyphText; 8] = [
    GlyphText { key: "army", lines: &["U.S. ARMY"], font: "bold 74px Arial", w: 640, h: 96, align: "center" },
    GlyphText {
        key: "data",
        lines: &["U.S. ARMY  UH-1H", "SERIAL NO. 72-21509", "SERVICE WITH JP-4 / JP-5", "OIL MIL-L-7808"],
        font: "bold 22px Arial",
        w: 320,
        h: 112,
        align: "left",
    },
    GlyphText { key: "fuel", lines: &["FUEL", "JP-4"], font: "bold 40px Arial", w: 160, h: 96, align: "center" },
    GlyphText { key: "nostep", lines: &["NO STEP"], font: "bold 40px Arial", w: 256, h: 56, align: "center" },
    GlyphText { key: "serial", lines: &["72-21509"], font: "bold 80px Arial", w: 512, h: 100, align: "center" },
    GlyphText { key: "ground", lines: &["GROUND HERE"], font: "bold 30px Arial", w: 256, h: 44, align: "center" },
    GlyphText { key: "step", lines: &["STEP"], font: "bold 40px Arial", w: 128, h: 56, align: "center" },
    GlyphText { key: "rescue", lines: &["< RESCUE"], font: "bold 30px Arial", w: 200, h: 50, align: "center" },
];

impl GlyphText {
    /// The CSS font the JS sets (`bold 74px Arial, "Liberation Sans", sans-serif`).
    pub fn css_font(&self) -> String {
        format!("{}, {FONT}", self.font)
    }

    /// What `glyphs(lines, { font, W, H, align })` draws on its canvas before reading it back (hueygeo.js): white
    /// text, baseline middle, line i at y = H (i + 0.5) / lines, x = 4 (left) or W / 2. The program rasterises this
    /// tape (ngc-raster, the machine's Arial / Liberation Sans) and hands the alpha bytes to
    /// [`HueyGlyphs::from_planes`]: `getImageData` is the one step here that needs pixels.
    pub fn draw(&self, c: &mut ngc_canvas::Ctx2d) {
        c.set_fill_style("#fff");
        c.set_font(&self.css_font());
        c.set_text_align(self.align);
        c.set_text_baseline("middle");
        let (w, h, n) = (self.w as f64, self.h as f64, self.lines.len() as f64);
        for (i, t) in self.lines.iter().enumerate() {
            c.fill_text(t, if self.align == "left" { 4.0 } else { w / 2.0 }, h * (i as f64 + 0.5) / n);
        }
    }

    /// [`GlyphText::draw`] on a canvas of the stencil's size.
    pub fn tape(&self, measure: &ngc_canvas::Measure) -> ngc_canvas::Tape {
        let mut c = ngc_canvas::Ctx2d::with_measure(self.w as u32, self.h as u32, measure.clone());
        self.draw(&mut c);
        c.into_tape()
    }
}

/// The stencils' samplers (`g.army`, `g.data`...), in [`GLYPH_TEXT`] order.
#[derive(Clone, Debug)]
pub struct HueyGlyphs {
    pub army: Glyphs,
    pub data: Glyphs,
    pub fuel: Glyphs,
    pub nostep: Glyphs,
    pub serial: Glyphs,
    pub ground: Glyphs,
    pub step: Glyphs,
    pub rescue: Glyphs,
}

impl HueyGlyphs {
    /// No canvas (the JS under Node): no lettering.
    pub fn none() -> HueyGlyphs {
        HueyGlyphs::from_planes(|_| None)
    }

    /// The canvas alpha planes (`plane(text)` returns W x H bytes, row 0 at the top, or `None` for no canvas).
    pub fn from_planes(mut plane: impl FnMut(&GlyphText) -> Option<Vec<u8>>) -> HueyGlyphs {
        let mut g = GLYPH_TEXT.iter().map(|t| match plane(t) {
            Some(a) => Glyphs::from_alpha(t.w, t.h, a),
            None => Glyphs::none(t.w, t.h),
        });
        let mut next = || g.next().expect("eight stencils");
        HueyGlyphs {
            army: next(),
            data: next(),
            fuel: next(),
            nostep: next(),
            serial: next(),
            ground: next(),
            step: next(),
            rescue: next(),
        }
    }
}

// ------------------------------------------------------------------------------------------------ the bake

/// `TEX`: the five bakes (`{ skin, dog, fin, door, glassMask }`, each `{ map, aux }`).
#[derive(Clone, Debug)]
pub struct HueyTextures {
    pub xr: bool,
    pub skin: Bake,
    pub dog: Bake,
    pub fin: Bake,
    pub door: Bake,
    pub glass_mask: Bake,
}

impl HueyTextures {
    /// Every texture as the model's materials name it (`huey.skin.map`, `huey.skin.aux`... `huey.glassMask.map`,
    /// `huey.glassMask.aux`), in bake order. The model uses all but `huey.glassMask.map` (all white, opaque).
    pub fn textures(&self) -> Vec<Texture> {
        self.clone().into_textures()
    }

    /// [`HueyTextures::textures`] without copying the bytes.
    pub fn into_textures(self) -> Vec<Texture> {
        let mut out = Vec::with_capacity(10);
        for (base, b) in [
            ("huey.skin", self.skin),
            ("huey.dog", self.dog),
            ("huey.fin", self.fin),
            ("huey.door", self.door),
            ("huey.glassMask", self.glass_mask),
        ] {
            out.extend(b.textures(base));
        }
        out
    }
}

/// The names of the textures the hi-fi model's materials use (every bake but `huey.glassMask.map`).
pub fn used_by_model(name: &str) -> bool {
    name != "huey.glassMask.map"
}

/// `buildTextures(S, D, xr, A)` without the process cache: `s` the fuselage surface, `d` the doghouse's, `glyphs`
/// the stencils. The arc-length space is the model's (`arcSpace(S)`, built here: its table depends on the surface
/// alone).
pub fn bake_huey_textures(s: &BodySurface, d: &BodySurface, xr: bool, g: &HueyGlyphs) -> HueyTextures {
    let a = h::arc_space(s);
    let r = if xr { 1.0 } else { 1.5 };
    let dim = |n: f64| (n * r) as usize;

    // ---- fuselage skin, in arc-length space (hueygeo.arcSpace): one texel density from the nose to the boom
    let skin = bake(
        dim(1024.0),
        dim(512.0),
        |u| {
            let z = s.z0 + u * (s.z1 - s.z0);
            let prm = s.params(z);
            a.column(z);
            (z, prm)
        },
        |(z, prm), _u, v, o| {
            let z = *z;
            let Some(phi) = a.phi_at(v) else {
                // past this section's perimeter: unused
                o.r = OD[0];
                o.g = OD[1];
                o.b = OD[2];
                return;
            };
            let side = if phi < PI { 1.0 } else { -1.0 };
            let c = m::cos(phi);
            let p = s.at(z, phi);
            let (x, y) = (p.x, p.y);
            let ax = x.abs();
            // noise coordinates continuous across the top and keel
            let w_top = c * c;
            let n_a = mix(fbm(z * 1.3, y * 1.3 + side * 7.0), fbm(z * 1.3 + 3.0, x * 1.3), w_top);
            let n_b = mix(vnoise(z * 9.0, y * 9.0 + side * 11.0), vnoise(z * 9.0 + 5.0, x * 9.0), w_top);
            let n_c = mix(vnoise(z * 40.0, y * 40.0 + side * 3.0), vnoise(z * 40.0 + 7.0, x * 40.0), w_top);
            // base paint with per-panel tone and touch-ups
            let pid = hash2(
                ((z + 5.0) / 0.62).floor(),
                ((y + 2.0) / (if c.abs() > 0.75 { 9.0 } else { 0.45 })).floor()
                    + (if c > 0.75 {
                        50.0
                    } else if c < -0.75 {
                        90.0
                    } else {
                        side * 20.0
                    }),
            );
            let k = 0.93 + 0.1 * n_a + 0.05 * (pid - 0.5);
            o.r = OD[0] * k;
            o.g = OD[1] * k;
            o.b = OD[2] * k;
            if pid > 0.86 {
                // fresher touch-up paint
                o.r *= 0.9;
                o.g *= 0.97;
                o.b *= 0.86;
            }
            if c > 0.35 {
                lerp3(o, [114.0, 113.0, 88.0], 0.22 * sstep(0.35, 0.9, c) * (0.5 + n_a)); // sun-faded top
            }
            if c < -0.45 {
                lerp3(o, [66.0, 60.0, 46.0], 0.4 * sstep(-0.45, -0.9, c) * (0.4 + n_a)); // belly grime
            }
            let mut bump = 0.5;
            let mut rough = 1.0;
            // panel lines (bump grooves) and rivet rows
            let mut pl: f64 = 0.0;
            if c.abs() < 0.97 {
                pl = m::max(pl, line_mask(h::sd_poly(z, y, &PDOOR, 0.0), 0.006));
            }
            if c > -0.2 && z < -3.0 && y < -0.3 {
                pl = m::max(pl, line_mask(h::sd_box(x, z + 3.36, 0.5, 0.26, 0.08), 0.005)); // nose avionics door
            }
            if c.abs() < 0.9 && z > 1.05 && z < 2.6 {
                // aft fuselage access panels
                pl = m::max(
                    m::max(pl, line_mask(h::sd_box(z - 1.62, y + 0.42, 0.42, 0.22, 0.03), 0.005)),
                    line_mask(h::sd_box(z - 1.62, y + 0.92, 0.42, 0.18, 0.03), 0.005),
                );
            }
            if c.abs() < 0.9 && z > 0.84 && z < 2.3 {
                pl = m::max(pl, line_mask(h::sd_box(z - 1.55, y + 0.02, 0.62, 0.2, 0.02), 0.005)); // hell-hole panel
            }
            for zs in [-1.88, -1.62, 0.86, 2.62, 3.12, 5.2, 7.05, 7.75] {
                pl = m::max(pl, line_mask(z - zs, 0.005)); // boom joints as -23-1 fig. 2-5
            }
            if c.abs() < 0.92 && z > -1.62 && z < -1.16 {
                // hinged panel
                pl = m::max(m::max(pl, line_mask(z + 1.16, 0.005)), line_mask(h::sd_poly(z, y, &HP_WIN, 0.0), 0.004));
            }
            if z > 2.7 {
                // boom lap joints: top / side skins and side / bottom skins
                pl = m::max(pl, line_mask(y - (prm[3] + 0.02), 0.005));
                if z < 7.0 {
                    pl = m::max(pl, line_mask(y - (prm[1] + 0.16), 0.005) * (if c.abs() < 0.95 { 1.0 } else { 0.0 }));
                }
            }
            if c < -0.7 && z > -3.0 && z < 2.5 {
                pl = m::max(pl, line_mask(ax - 0.62, 0.005)); // belly panels
            }
            let along = if c.abs() > 0.7 { x } else { y };
            let mut rv: f64 = 0.0;
            for zs in [-1.88, -1.62, 0.86, 2.62, 3.12, 5.2, 7.05, 7.75, -0.6, 0.3, 1.3, 2.0] {
                let dz = (z - zs - 0.014).abs();
                if dz < 0.006 {
                    let f = (frac(along, 0.045) - 0.5).abs();
                    if f < 0.14 {
                        rv = m::max(rv, 1.0 - dz / 0.006);
                    }
                }
            }
            if c.abs() < 0.85 {
                for ys in [0.1, -0.62] {
                    let dy = (y - ys).abs();
                    if dy < 0.006 && z > -1.85 && z < 2.6 {
                        let f = (frac(z, 0.045) - 0.5).abs();
                        if f < 0.14 {
                            rv = m::max(rv, 1.0 - dy / 0.006);
                        }
                    }
                }
            }
            if z > 2.7 && c.abs() < 0.95 {
                // rivet rows along the boom lap joints
                for ys in [prm[3] + 0.02 + 0.014, prm[1] + 0.16 + 0.014] {
                    let dy = (y - ys).abs();
                    if dy < 0.006 {
                        let f = (frac(z, 0.04) - 0.5).abs();
                        if f < 0.14 {
                            rv = m::max(rv, 1.0 - dy / 0.006);
                        }
                    }
                }
            }
            // RESCUE arrows at the crew doors and STEP at the kick-in steps
            if c.abs() < 0.9 && z > -1.98 && z < -1.66 && y > -0.36 && y < -0.28 {
                let mm = g
                    .rescue
                    .sample(if side > 0.0 { (-1.66 - z) / 0.32 } else { (z + 1.98) / 0.32 }, (-0.28 - y) / 0.08);
                if mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.85);
                }
            }
            if c.abs() < 0.9 && z > 0.9 && z < 1.1 && y > -0.74 && y < -0.7 {
                let mm = g.step.sample(if side > 0.0 { (1.1 - z) / 0.2 } else { (z - 0.9) / 0.2 }, (-0.7 - y) / 0.04);
                if mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.85);
                }
            }
            o.r *= 1.0 - 0.38 * pl;
            o.g *= 1.0 - 0.38 * pl;
            o.b *= 1.0 - 0.38 * pl;
            bump -= 0.3 * pl;
            bump += 0.22 * rv;
            o.r += 6.0 * rv;
            o.g += 6.0 * rv;
            o.b += 5.0 * rv;
            // oil and hydraulic streaks running down from the transmission deck and the aft fuselage
            let mut oil: f64 = 0.0;
            if c.abs() < 0.93 && y < 0.42 {
                let src = if z > -0.9 && z < 2.6 { 0.42 } else { -9.0 };
                if src > -9.0 {
                    let fall = src - y;
                    let str_ = sstep(0.6, 0.9, vnoise(z * 22.0 + side * 13.0, 0.3 + fall * 0.6))
                        * m::exp(-fall / (if z > 1.6 { 0.9 } else { 0.45 }));
                    oil = str_ * (if z > 1.6 { 0.75 } else { 0.45 });
                }
            }
            if c < -0.5 && z > 1.4 && z < 3.6 {
                oil = m::max(oil, 0.5 * sstep(0.45, 0.8, n_b)); // under the engine
            }
            lerp3(o, OIL, oil);
            rough -= 0.35 * oil;
            // exhaust soot along the top of the aft fuselage and the boom
            if z > 2.3 && c > -0.1 {
                let sv = m::exp(-(z - 2.5) / 1.9)
                    * sstep(-0.1, 0.75, c)
                    * (0.55 + 0.45 * n_a)
                    * (if z < 2.5 { sstep(2.3, 2.5, z) } else { 1.0 });
                lerp3(o, SOOT, clamp(sv * 0.85, 0.0, 0.82));
                rough += 0.1 * sv;
            }
            // worn paint: door sills and edges, the step, the nose, the roof walk
            let mut wear: f64 = 0.0;
            let d_door = h::sd_box(z - DOORWAY_Z, y - DOORWAY_Y, DOORWAY_HZ, DOORWAY_HY, 0.04);
            if c.abs() < 0.95 {
                wear = m::max(wear, (1.0 - sstep(0.0, 0.07, d_door)) * (if y < -0.95 { 1.0 } else { 0.45 }));
            }
            if c.abs() < 0.97 {
                wear = m::max(wear, (1.0 - sstep(0.0, 0.03, h::sd_poly(z, y, &PDOOR, 0.0).abs())) * 0.5);
            }
            if z < -3.4 {
                wear = m::max(wear, 0.55 * sstep(-3.4, -3.69, z));
            }
            if c > 0.85 && z > -0.95 && z < 2.5 {
                wear = m::max(wear, 0.35);
            }
            if wear > 0.0 && n_c * 0.6 + n_b * 0.4 > 1.0 - wear * 0.4 {
                lerp3(o, BARE, 0.6);
                rough = 0.6;
                bump -= 0.04;
            }
            // markings: U.S. ARMY on the boom, data block (left nose), fuel filler (right, aft of the cargo door),
            // GROUND HERE
            if z > 3.3 && z < 4.9 && c.abs() < 0.6 {
                let tx = if side > 0.0 { (4.75 - z) / 1.3 } else { (z - 3.45) / 1.3 };
                let ty = (-0.12 - y) / 0.22;
                let mm = g.army.sample(tx, ty);
                if mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.92);
                }
            }
            if side < 0.0 && z > -3.2 && z < -2.8 && y > -0.84 && y < -0.66 {
                let mm = g.data.sample((z + 3.2) / 0.4, (-0.66 - y) / 0.18);
                if mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.9);
                }
            }
            if side > 0.0 && z > 1.0 && z < 1.65 && c.abs() < 0.8 {
                let dc = m::hypot2(z - 1.42, y + 0.25);
                if dc < 0.075 {
                    let ring = line_mask(dc - 0.065, 0.008);
                    lerp3(o, [52.0, 54.0, 40.0], 0.6);
                    lerp3(o, STENCIL, ring);
                    bump = 0.62 - 0.3 * ring;
                    if dc < 0.012 {
                        lerp3(o, [90.0, 92.0, 86.0], 0.8);
                    }
                }
                let mm = g.fuel.sample((1.65 - z) / 0.22, (-0.1 - y) / 0.13);
                if z > 1.43 && mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.9);
                }
            }
            if side < 0.0 && z > -1.62 && z < -1.27 && y < -1.12 && y > -1.2 {
                let mm = g.ground.sample((z + 1.62) / 0.35, (-1.12 - y) / 0.08);
                if mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.85);
                }
            }
            // cut-outs: alpha = signed distance ramp; under the glass a dark tinted pane (mid LOD draws no cut-outs)
            let hd = hole_sdf(z, x, y, c, true);
            o.a = clamp(0.5 + hd / 0.03, 0.0, 1.0);
            if hd < 0.02 {
                let gl = is_glass(z, y, c);
                let t = sstep(0.02, -0.01, hd);
                if gl {
                    lerp3(o, if z > -2.05 && c > 0.3 { [26.0, 54.0, 36.0] } else { [34.0, 46.0, 46.0] }, t);
                    rough = mix(rough, 0.12, t);
                } else {
                    lerp3(o, [26.0, 28.0, 24.0], t);
                }
            }
            o.bump = bump;
            o.rough = clamp(rough, 0.3, 1.2) / 1.2;
        },
        8,
    );

    // ---- doghouse (transmission and engine cowling)
    let dog = bake(
        dim(512.0),
        dim(256.0),
        |u| d.z0 + u * (d.z1 - d.z0),
        |&z, _u, v, o| {
            let phi = v * TAU;
            let side = if phi < PI { 1.0 } else { -1.0 };
            let c = m::cos(phi);
            let p = d.at(z, phi);
            let (x, y) = (p.x, p.y);
            let n_a = mix(fbm(z * 1.3, y * 1.3 + side * 7.0), fbm(z * 1.3 + 3.0, x * 1.3), c * c);
            let n_b = vnoise(z * 30.0 + side * 5.0, (if c > 0.6 { x } else { y }) * 30.0);
            let k = 0.93 + 0.1 * n_a;
            o.r = OD[0] * k * 0.97;
            o.g = OD[1] * k * 0.98;
            o.b = OD[2] * k;
            if c > 0.35 {
                lerp3(o, [114.0, 113.0, 88.0], 0.25 * sstep(0.35, 0.9, c) * (0.5 + n_a));
            }
            let mut bump = 0.5;
            let mut rough = 1.0;
            let mut pl: f64 = 0.0;
            // cowl seams and access doors
            pl = m::max(pl, line_mask(y - 0.7, 0.005) * (if c.abs() < 0.9 { 1.0 } else { 0.0 }));
            for zs in [-0.6, 0.15, 0.95, 1.9] {
                pl = m::max(pl, line_mask(z - zs, 0.005));
            }
            if c.abs() < 0.9 {
                pl = m::max(pl, line_mask(h::sd_box(z - 1.42, y - 0.56, 0.4, 0.1, 0.03), 0.005));
            }
            if c > 0.6 {
                pl = m::max(pl, line_mask(x.abs() - 0.3, 0.005) * (if z > 0.2 && z < 1.9 { 1.0 } else { 0.0 }));
            }
            o.r *= 1.0 - 0.38 * pl;
            o.g *= 1.0 - 0.38 * pl;
            o.b *= 1.0 - 0.38 * pl;
            bump -= 0.3 * pl;
            // louvre pairs down the upper cowl's sides aft of the intake screens, Dzus fasteners (slotted round
            // heads, 9 cm pitch) along the cowl door seams
            if c.abs() < 0.9 && z > 0.9 && z < 1.85 {
                for zc in [1.02, 1.37, 1.72] {
                    for yc in [0.585, 0.645] {
                        let sl = h::sd_box(z - zc, y - yc, 0.065, 0.009, 0.006);
                        if sl < 0.0 {
                            let e = clamp(-sl / 0.006, 0.0, 1.0);
                            bump = 0.5 - 0.3 * e;
                            lerp3(o, [30.0, 32.0, 24.0], 0.5 * e);
                        }
                    }
                }
            }
            {
                let mut dz: f64 = 1.0;
                for zs in [-0.6, 0.15, 0.95, 1.9] {
                    dz = m::min(dz, (z - zs - 0.02).abs());
                }
                let dy = (y - 0.7 + 0.02).abs();
                let along = if c.abs() < 0.9 { y } else { x };
                let f1 = (frac(along, 0.09) - 0.5).abs() * 0.09;
                let f2 = (frac(z, 0.09) - 0.5).abs() * 0.09;
                let dd = m::min(
                    if dz < 0.01 { m::hypot2(dz, f1) } else { 1.0 },
                    if dy < 0.01 && c.abs() < 0.9 { m::hypot2(dy, f2) } else { 1.0 },
                );
                if dd < 0.006 {
                    let e = 1.0 - dd / 0.006;
                    bump += 0.25 * e;
                    o.r += 8.0 * e;
                    o.g += 8.0 * e;
                    o.b += 6.0 * e;
                    if dd < 0.0015 {
                        bump -= 0.3;
                    }
                }
            }
            // engine air intake screens (both sides, aft of the transmission)
            let sd = if c.abs() < 0.9 { h::sd_box(z - 0.56, y - 0.6, 0.2, 0.11, 0.025) } else { 1.0 };
            if sd < 0.0 {
                let gx = (frac(z, 0.011) - 0.5).abs();
                let gy = (frac(y, 0.011) - 0.5).abs();
                let wire = m::max(1.0 - sstep(0.12, 0.25, gx), 1.0 - sstep(0.12, 0.25, gy));
                o.r = mix(18.0, 70.0, wire);
                o.g = mix(19.0, 72.0, wire);
                o.b = mix(16.0, 62.0, wire);
                bump = 0.3 + 0.25 * wire;
                rough = 0.9;
            } else if sd < 0.02 {
                lerp3(o, [40.0, 42.0, 30.0], 0.6);
                bump = 0.62;
            }
            // oil cooler / heat: soot and oil at the aft end, oil around the transmission
            if z > 1.95 {
                lerp3(o, SOOT, clamp(sstep(1.95, 2.5, z) * (0.5 + 0.5 * n_a) * 0.85, 0.0, 0.85));
            }
            if z < -0.5 && c.abs() < 0.8 {
                let sv = sstep(0.62, 0.9, vnoise(z * 20.0 + side * 7.0, y * 3.0)) * 0.5;
                lerp3(o, OIL, sv);
                rough -= 0.3 * sv;
            }
            if c > 0.7 && z > 0.3 && z < 1.9 && n_b > 0.86 {
                lerp3(o, BARE, 0.45); // roof walk chips
                rough = 0.7;
            }
            if z > 0.35 && z < 0.95 && c > 0.55 {
                // read from beside the aircraft: letters' tops inboard
                let mm = g.nostep.sample((if side > 0.0 { 0.95 - z } else { z - 0.35 }) / 0.6, (x.abs() - 0.28) / 0.12);
                if mm > 0.0 {
                    lerp3(o, STENCIL, mm * 0.85);
                }
            }
            o.bump = bump;
            o.rough = clamp(rough, 0.3, 1.2) / 1.2;
        },
        8,
    );

    // ---- vertical fin (two sides: u < 0.5 right, u >= 0.5 left; u maps to z 7.1..9.1, v to y -0.05..1.70)
    let fin = bake(
        dim(256.0),
        dim(256.0),
        |_| (),
        |_, u, v, o| {
            let side = if u < 0.5 { 1.0 } else { -1.0 };
            let zz = 6.9 + (u % 0.5) * 2.0 * 2.0;
            let y = -0.05 + v * 1.75;
            let n_a = fbm(zz * 1.3, y * 1.3 + side * 7.0);
            let k = 0.93 + 0.1 * n_a;
            o.r = OD[0] * k;
            o.g = OD[1] * k;
            o.b = OD[2] * k;
            let mut pl: f64 = 0.0;
            for ys in [0.55, 1.05] {
                pl = m::max(pl, line_mask(y - ys, 0.005));
            }
            o.r *= 1.0 - 0.35 * pl;
            o.g *= 1.0 - 0.35 * pl;
            o.b *= 1.0 - 0.35 * pl;
            o.bump = 0.5 - 0.3 * pl;
            lerp3(o, SOOT, clamp(0.25 * (1.0 - sstep(0.05, 0.6, y)) * (0.5 + n_a), 0.0, 0.4));
            let mm = g.serial.sample(if side > 0.0 { (8.5 - zz) / 0.6 } else { (zz - 7.9) / 0.6 }, (0.98 - y) / 0.15);
            if mm > 0.0 {
                lerp3(o, STENCIL, mm * 0.92);
            }
            o.rough = 1.0 / 1.2;
        },
        8,
    );

    // ---- sliding cargo door (u: door-local z -0.98..0.98, v: y 0.36 .. -1.16)
    let door = bake(
        dim(256.0),
        dim(256.0),
        |_| (),
        |_, u, v, o| {
            let zz = -0.98 + u * 1.96;
            let y = 0.36 - v * 1.52;
            let n_a = fbm(zz * 1.3 + 40.0, y * 1.3);
            let k = 0.93 + 0.1 * n_a;
            o.r = OD[0] * k;
            o.g = OD[1] * k;
            o.b = OD[2] * k;
            let mut pl = line_mask(h::sd_box(zz, y + 0.41, 0.91, 0.68, 0.05), 0.005);
            let mut wear: f64 = 0.0;
            pl = m::max(pl, line_mask(y + 0.55, 0.005));
            o.r *= 1.0 - 0.35 * pl;
            o.g *= 1.0 - 0.35 * pl;
            o.b *= 1.0 - 0.35 * pl;
            let mut bump = 0.5 - 0.3 * pl;
            let mut rough = 1.0;
            let hdl = h::sd_box(zz + 0.74, y + 0.5, 0.07, 0.035, 0.02);
            if hdl < 0.0 {
                lerp3(o, [30.0, 31.0, 27.0], 0.8);
                bump = 0.3;
                wear = 0.6;
            }
            wear = m::max(wear, 1.0 - sstep(0.0, 0.05, -h::sd_box(zz, y + 0.41, 0.98, 0.76, 0.0)));
            if wear > 0.0 && vnoise(zz * 40.0, y * 40.0) > 1.0 - wear * 0.5 {
                lerp3(o, BARE, 0.8);
                rough = 0.55;
            }
            let oil = sstep(0.62, 0.9, vnoise(zz * 22.0, 2.0 + (0.36 - y) * 0.5)) * m::exp(-(0.36 - y) / 0.5) * 0.35;
            lerp3(o, OIL, oil);
            // two windows (side view: z -0.95..-0.24, -0.03..0.58)
            let hd = m::min(
                h::sd_box(zz + 0.415, y + 0.22, 0.35, 0.3, 0.06),
                h::sd_box(zz - 0.455, y + 0.22, 0.3, 0.3, 0.06),
            );
            o.a = clamp(0.5 + hd / 0.03, 0.0, 1.0);
            if hd < 0.02 {
                lerp3(o, [34.0, 46.0, 46.0], sstep(0.02, -0.01, hd));
                rough = 0.15;
            }
            o.bump = bump;
            o.rough = rough / 1.2;
        },
        8,
    );

    // glass masks: the inverse of the cut-outs where glass belongs (u over the nose z -3.7 .. -1.0)
    let glass_mask = bake(
        dim(512.0),
        dim(256.0),
        |_| (),
        |_, u, v, o| {
            let zz = -3.7 + u * 2.7;
            let phi = v * TAU;
            let c = m::cos(phi);
            let p = s.at(zz, phi);
            let hd = hole_sdf(zz, p.x, p.y, c, false);
            o.r = 255.0;
            o.g = 255.0;
            o.b = 255.0;
            o.a = 1.0;
            o.bump = 0.5;
            o.rough = clamp(0.5 - hd / 0.03, 0.0, 1.0); // alphaMap reads .g of aux
        },
        8,
    );

    HueyTextures { xr, skin, dog, fin, door, glass_mask }
}

fn bake<C>(
    w: usize,
    h: usize,
    column: impl FnMut(f64) -> C,
    f: impl FnMut(&C, f64, f64, &mut Texel),
    aniso: u32,
) -> Bake {
    h::bake(w, h, column, f, aniso)
}

// ------------------------------------------------------------------------------------------------ the process cache

static GLYPHS: OnceLock<HueyGlyphs> = OnceLock::new();
/// The ten textures in bake order with whether the bake was XR's (the bytes are shared: `Texture::data` is an `Arc`).
static TEX: OnceLock<(bool, Vec<Texture>)> = OnceLock::new();

/// Hands the bake the canvas alpha planes of the stencils (the browser's `document`). Only before the first bake (the
/// JS draws them inside `buildTextures`); false if a bake or an earlier call came first.
pub fn install_huey_glyphs(g: HueyGlyphs) -> bool {
    TEX.get().is_none() && GLYPHS.set(g).is_ok()
}

/// `TEX`: the ten textures baked once per process, at the resolution of the first call's `xr` (as the JS: a later XR
/// build reuses a desktop bake and the other way round), with the stencils installed by [`install_huey_glyphs`] or
/// none. Returns them in bake order, and whether they are the XR bake.
pub fn huey_textures(s: &BodySurface, d: &BodySurface, xr: bool) -> &'static (bool, Vec<Texture>) {
    TEX.get_or_init(|| (xr, bake_huey_textures(s, d, xr, GLYPHS.get_or_init(HueyGlyphs::none)).into_textures()))
}

/// The two surfaces `buildHueyHiFi` bakes on: `S = bodySurface(FUS)` and `Dg = bodySurface(DOG)`.
pub fn huey_surfaces() -> (BodySurface, BodySurface) {
    let tr = crate::hueyhifi::Trace::new();
    (h::body_surface(&crate::hueyhifi::fus_keys(&tr)), h::body_surface(&crate::hueyhifi::dog_keys(&tr)))
}
