//! The fixed-wing aircraft's markings as the JS draws them, call for call, on a [`Ctx2d`]: jetmodel.js (the FSD
//! Hornet's `texOf` stencils, ejection triangle, test square, `starBar`, chevron), tomcatmodel.js (`tailArt`,
//! `noseNumber`, `stencil`, `starTex`), c130model.js (`decalTex`: the prop blur, `text`, `starBar`, the prop warning,
//! the walkways), sr71model.js (`txt`, `star`), rwmodel.js (`rwTex`), on meshkit.js's `drawStarBar` /
//! `drawRunawayMark` ([`crate::meshkit`]). Golden: tools/golden/models/canvas-jets.mjs, test tests/canvas_jets.rs.
//!
//! Each model answers the canvas contract (native-briefs/canvas.md) over the list it already kept
//! (`canvases: Vec<CanvasTex>`, keys in creation order): `canvas_names()` and `draw_canvas(name, &measure)`. All
//! static (drawn once, cached by key in the JS). The C-130's text and insignia take `Math.random` (chipped-paint flecks,
//! scuffs): [`C130::draw_canvas_with`] takes the generator; [`C130::draw_canvas`] uses a fixed seeded one per canvas.

use crate::c130model::C130;
use crate::jetmodel::Jet;
use crate::meshkit::{CanvasTex, draw_runaway_mark, draw_star_bar};
use crate::rwmodel::{Reaper, Shahed, Shrike};
use crate::sr71model::Sr71;
use crate::tomcatmodel::Tomcat;
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::rng::Mulberry32;
use std::f64::consts::PI;

/// The canvas named `name` in `list`, drawn by `draw(ctx, key, w, h)`.
fn draw_listed(
    list: &[CanvasTex],
    name: &str,
    measure: &Measure,
    draw: impl FnOnce(&mut Ctx2d, &str, f64, f64),
) -> Option<Tape> {
    let cv = list.iter().find(|c| c.key == name)?;
    let mut c = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
    draw(&mut c, &cv.key, cv.width as f64, cv.height as f64);
    Some(c.into_tape())
}

fn names(list: &[CanvasTex]) -> Vec<String> {
    list.iter().map(|c| c.key.clone()).collect()
}

// ------------------------------------------------------------------------------------------------ the Hornet

/// jetmodel.js `INK`
const INK: &str = "#16191c";

/// jetmodel.js `stencil(x, t, cx, cy, px, col = INK)`
fn stencil(x: &mut Ctx2d, t: &str, cx: f64, cy: f64, px: f64, col: &str) {
    x.set_font(&format!("bold {}px \"Arial Narrow\", Arial, sans-serif", js_num_str(px)));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.set_fill_style(col);
    x.fill_text(t, cx, cy);
}

/// jetmodel.js `starBar(x, w, h)`: the national insignia with a blue border.
fn jet_star_bar(x: &mut Ctx2d, w: f64, h: f64) {
    let (cx, cy, r, blue) = (w / 2.0, h / 2.0, h * 0.44, "#1c2f6e");
    x.set_fill_style(blue);
    x.fill_rect(cx - r * 2.12, cy - r * 0.31 - r * 0.12, r * 4.24, r * 0.74);
    x.set_fill_style("#f4f4f0");
    x.fill_rect(cx - r * 2.0, cy - r * 0.31, r * 4.0, r * 0.5);
    x.set_fill_style("#b0202a");
    x.fill_rect(cx - r * 2.0, cy - r * 0.31 + r * 0.25 - r / 12.0, r * 4.0, r / 6.0);
    x.set_fill_style(blue);
    x.begin_path();
    x.arc(cx, cy, r * 1.08, 0.0, 7.0);
    x.fill();
    x.set_fill_style("#f4f4f0");
    x.begin_path();
    for i in 0..10 {
        let a = -PI / 2.0 + i as f64 * PI / 5.0;
        let rr = if i % 2 != 0 { r * 0.38 } else { r };
        x.line_to(cx + m::cos(a) * rr, cy + m::sin(a) * rr);
    }
    x.fill();
}

impl Jet {
    /// The canvas textures the Hornet's decals name, in creation order (`fsdNose<n>`, `fsdNavy`, `ejectTri`, ...).
    pub fn canvas_names(&self) -> Vec<String> {
        names(&self.canvases)
    }

    /// The named decal as `texOf` draws it (cleared, then the drawing). `None` for a name the Hornet has not.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        draw_listed(&self.canvases, name, measure, |x, key, w, h| {
            x.clear_rect(0.0, 0.0, w, h);
            if let Some(n) = key.strip_prefix("fsdNose") {
                stencil(x, n, w / 2.0, h / 2.0 + 4.0, 110.0, INK);
            } else if let Some(n) = key.strip_prefix("fsdFinW") {
                stencil(x, n, w / 2.0, h / 2.0 + 4.0, 116.0, "#f4f4f0");
            } else if let Some(n) = key.strip_prefix("buno") {
                stencil(x, n, w / 2.0, h / 2.0 + 2.0, 40.0, INK);
            } else {
                match key {
                    "fsdNavy" => stencil(x, "NAVY", w / 2.0, h / 2.0 + 2.0, 54.0, INK),
                    "titleMarines" => stencil(x, "MARINES", w / 2.0, h / 2.0 + 2.0, 56.0, INK),
                    "ejectTri" => {
                        x.set_fill_style("#d42a1c");
                        x.begin_path();
                        x.move_to(w / 2.0, 3.0);
                        x.line_to(w - 3.0, h - 6.0);
                        x.line_to(3.0, h - 6.0);
                        x.close_path();
                        x.fill();
                        x.set_fill_style("#f2f0e8");
                        x.begin_path();
                        x.move_to(w / 2.0, 18.0);
                        x.line_to(w - 15.0, h - 13.0);
                        x.line_to(15.0, h - 13.0);
                        x.close_path();
                        x.fill();
                        stencil(x, "EJECT", w / 2.0, h - 19.0, 10.0, "#111");
                    }
                    "testSq" => {
                        x.set_fill_style("#ff6a1a");
                        x.fill_rect(2.0, 2.0, w - 4.0, h - 4.0);
                    }
                    "starBar" => jet_star_bar(x, w, h),
                    "chevron" => {
                        x.set_stroke_style("#c8202a");
                        x.set_line_width(9.0);
                        x.begin_path();
                        x.move_to(8.0, 10.0);
                        x.line_to(w - 10.0, h / 2.0);
                        x.line_to(8.0, h - 10.0);
                        x.stroke();
                    }
                    other => unreachable!("Hornet canvas {other}"),
                }
            }
        })
    }
}

// ------------------------------------------------------------------------------------------------ the Tomcat

/// tomcatmodel.js `ART`: the tail art's centre and size in fin coordinates (z along the fin, h up it).
const ART_Z: f64 = 6.0;
const ART_H: f64 = 1.30;
const ART_SIZE: f64 = 2.4;

/// tomcatmodel.js `tailArt(modex, s)`: VF-84's skull and crossbones and the AJ tail code, per side (`s` -1 left).
fn tail_art(x: &mut Ctx2d, s: f64, w: f64, hh: f64) {
    x.clear_rect(0.0, 0.0, w, hh);
    let px = |z: f64| (0.5 + (if s > 0.0 { ART_Z - z } else { z - ART_Z }) / ART_SIZE) * w;
    let py = |h: f64| (0.5 - (h - ART_H) / ART_SIZE) * hh;
    let mm = w / ART_SIZE;
    x.set_fill_style("#f2f2ee");
    x.set_stroke_style("#f2f2ee");
    let (cx, cy, r) = (px(5.86), py(1.32), 0.2 * mm); // the skull, between the leading edge and the rudder hinge
    x.set_line_cap("round");
    x.set_line_width(0.075 * mm); // the crossbones
    for d in [-1.0, 1.0] {
        x.begin_path();
        x.move_to(cx - r * 2.0, cy + d * r * 1.7);
        x.line_to(cx + r * 2.0, cy - d * r * 1.7 + r * 0.2);
        x.stroke();
        for e in [-1.0, 1.0] {
            x.begin_path();
            x.arc(cx + e * r * 2.05, cy + (if e == -1.0 { d } else { -d }) * r * 1.72, 0.045 * mm, 0.0, PI * 2.0);
            x.fill();
        }
    }
    x.begin_path();
    x.arc(cx, cy - r * 0.15, r, 0.0, PI * 2.0);
    x.fill();
    x.fill_rect(cx - r * 0.55, cy + r * 0.5, r * 1.1, r * 0.55); // the skull, the jaw
    x.set_fill_style("#121314");
    for e in [-1.0, 1.0] {
        x.begin_path();
        x.ellipse(cx + e * r * 0.4, cy - r * 0.2, r * 0.27, r * 0.32, 0.0, 0.0, PI * 2.0);
        x.fill();
    }
    x.begin_path();
    x.move_to(cx, cy + r * 0.05);
    x.line_to(cx - r * 0.12, cy + r * 0.32);
    x.line_to(cx + r * 0.12, cy + r * 0.32);
    x.fill();
    for k in -2..=2 {
        x.fill_rect(cx + k as f64 * r * 0.22 - 1.0, cy + r * 0.62, 2.0, r * 0.4);
    }
    // AJ: block letters 0.34 m tall, white, centred on the fixed fin under the cap
    x.set_fill_style("#f2f2ee");
    x.set_font(&format!("bold {}px sans-serif", js_num_str(m::round(0.34 * mm * 1.33))));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.fill_text("AJ", px(6.38), py(2.0));
}

/// tomcatmodel.js `stencil(key, text, px = 30, col = '#1b1e22')` and `noseNumber`'s drawing: centred bold sans text.
fn sans_text(x: &mut Ctx2d, w: f64, h: f64, text: &str, px: f64, col: &str, dy: f64) {
    x.clear_rect(0.0, 0.0, w, h);
    x.set_font(&format!("bold {}px sans-serif", js_num_str(px)));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.set_fill_style(col);
    if dy == 0.0 {
        x.fill_text(text, w * 0.5, h * 0.5);
    } else {
        x.fill_text(text, w / 2.0, h / 2.0 + dy);
    }
}

impl Tomcat {
    /// The canvas textures the Tomcat's decals name, in creation order (`tcatTailAJ<modex>L` / `R`, `starbar`, ...).
    pub fn canvas_names(&self) -> Vec<String> {
        names(&self.canvases)
    }

    /// The named decal as meshkit.js `canvasTex` draws it. `None` for a name the Tomcat has not.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        draw_listed(&self.canvases, name, measure, |x, key, w, h| {
            if let Some(rest) = key.strip_prefix("tcatTailAJ") {
                tail_art(x, if rest.ends_with('L') { -1.0 } else { 1.0 }, w, h);
            } else if let Some(modex) = key.strip_prefix("tcatModex") {
                sans_text(x, w, h, modex, 48.0, "#1b1e22", 2.0);
            } else {
                match key {
                    "starbar" => {
                        x.clear_rect(0.0, 0.0, w, h);
                        draw_star_bar(x, w, h, false);
                    }
                    "tcatStnavyW" | "tcatStnavy" => sans_text(x, w, h, "NAVY", 44.0, "#1b1e22", 0.0),
                    "tcatStrescue" => sans_text(x, w, h, "RESCUE", 22.0, "#c8361c", 0.0),
                    other => unreachable!("Tomcat canvas {other}"),
                }
            }
        })
    }
}

// ------------------------------------------------------------------------------------------------ the C-130

/// c130model.js `text(x, w, h, str, size, col = '#141414', font = 'bold')`: centred stencil, then 40 chipped-paint
/// flecks at random.
#[allow(clippy::too_many_arguments)]
fn c130_text(x: &mut Ctx2d, w: f64, h: f64, s: &str, size: f64, col: &str, rnd: &mut dyn FnMut() -> f64) {
    x.set_font(&format!("bold {}px \"Arial Narrow\", Arial, sans-serif", js_num_str(size)));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.set_fill_style(col);
    x.fill_text(s, w / 2.0, h / 2.0 + size * 0.04);
    x.set_fill_style("rgba(200,200,190,0.25)");
    for _ in 0..40 {
        let (a, b, c) = (rnd() * w, rnd() * h, 1.0 + rnd() * 4.0);
        x.fill_rect(a, b, c, 1.0); // chipped paint
    }
}

/// c130model.js `starBar(x, w, h)`: the 1947 star-and-bar in true proportions, 30 scuffs at random.
fn c130_star_bar(x: &mut Ctx2d, w: f64, h: f64, rnd: &mut dyn FnMut() -> f64) {
    let (r, cx, cy) = (h * 0.42, w / 2.0, h / 2.0);
    x.set_fill_style("#1d2a55");
    x.begin_path();
    x.arc(cx, cy, r, 0.0, 7.0);
    x.fill();
    x.fill_rect(cx - r * 2.05, cy - r * 0.55, r * 4.1, r * 1.1);
    x.set_fill_style("#f4f4ef");
    x.fill_rect(cx - r * 1.95, cy - r * 0.45, r * 3.9, r * 0.9);
    x.set_fill_style("#b3242a");
    x.fill_rect(cx - r * 1.95, cy - r * 0.16, r * 3.9, r * 0.32);
    x.set_fill_style("#f4f4ef");
    x.begin_path();
    for i in 0..10 {
        let a = -PI / 2.0 + i as f64 * PI / 5.0;
        let rr = if i % 2 != 0 { r * 0.382 } else { r * 0.97 };
        x.line_to(cx + m::cos(a) * rr, cy + m::sin(a) * rr);
    }
    x.fill();
    x.set_fill_style("rgba(40,40,30,0.18)");
    for _ in 0..30 {
        let (a, b, c, d) = (rnd() * w, rnd() * h, 2.0 + rnd() * 6.0, 1.0 + rnd() * 2.0);
        x.fill_rect(a, b, c, d); // scuffs
    }
}

impl C130 {
    /// The canvas textures the C-130's decals name, in creation order (`blur`, `marines`, ... `walk`).
    pub fn canvas_names(&self) -> Vec<String> {
        names(&self.canvases)
    }

    /// The named decal as `decalTex` draws it, its flecks and scuffs from `rnd` (the JS's `Math.random`, called in the
    /// JS's order). `None` for a name the C-130 has not.
    pub fn draw_canvas_with(&self, name: &str, measure: &Measure, rnd: &mut dyn FnMut() -> f64) -> Option<Tape> {
        draw_listed(&self.canvases, name, measure, |x, key, w, h| match key {
            "blur" => {
                let gr = x.create_radial_gradient(w / 2.0, h / 2.0, 6.0, w / 2.0, h / 2.0, w / 2.0);
                x.add_color_stop(gr, 0.0, "rgba(20,20,20,0.0)");
                x.add_color_stop(gr, 0.18, "rgba(25,25,25,0.6)");
                x.add_color_stop(gr, 0.86, "rgba(30,30,30,0.42)");
                x.add_color_stop(gr, 0.9, "rgba(210,180,30,0.5)");
                x.add_color_stop(gr, 0.985, "rgba(210,180,30,0.35)");
                x.add_color_stop(gr, 1.0, "rgba(0,0,0,0)");
                x.set_fill_gradient(gr);
                x.fill_rect(0.0, 0.0, w, h);
            }
            "marines" => c130_text(x, w, h, "MARINES", 82.0, "#141414", rnd),
            "qb" => c130_text(x, w, h, "QB", 170.0, "#141414", rnd),
            "buno" => {
                c130_text(x, w, h * 0.55, "160021", 40.0, "#141414", rnd);
                x.translate(0.0, h * 0.45);
                c130_text(x, w, h * 0.55, "VMGR-352", 30.0, "#141414", rnd);
            }
            "navy" => c130_text(x, w, h, "U.S. MARINE CORPS", 44.0, "#141414", rnd),
            "star" => c130_star_bar(x, w, h, rnd),
            "nostep" => c130_text(x, w, h, "NO STEP", 34.0, "#2a2a2a", rnd),
            "rescue" => {
                x.set_stroke_style("#d84a18");
                x.set_line_width(6.0);
                for i in 0..4 {
                    let i = i as f64;
                    x.begin_path();
                    x.move_to(10.0 + i * 4.0, 10.0 + i * 4.0);
                    x.line_to(w - 10.0 - i * 4.0, 10.0 + i * 4.0);
                    x.stroke();
                }
                c130_text(x, w, h + 30.0, "RESCUE", 26.0, "#d84a18", rnd);
            }
            "propwarn" => {
                x.set_fill_style("#f2f2ea");
                x.fill_rect(0.0, 0.0, w, h);
                x.set_fill_style("#c0281c");
                x.fill_rect(8.0, 0.0, w - 16.0, h);
                x.save();
                x.translate(w / 2.0, h / 2.0);
                x.rotate(-PI / 2.0);
                x.set_font("bold 26px Arial");
                x.set_text_align("center");
                x.set_text_baseline("middle");
                x.set_fill_style("#f2f2ea");
                x.fill_text("DANGER  PROPELLER", 0.0, 1.0);
                x.restore();
            }
            "walk" => {
                x.set_fill_style("#1a1a1a");
                x.fill_rect(0.0, 2.0, w, 3.0);
                x.fill_rect(0.0, h - 5.0, w, 3.0);
            }
            other => unreachable!("C-130 canvas {other}"),
        })
    }

    /// [`C130::draw_canvas_with`] with a fixed generator per canvas (the JS's flecks come from an unseeded
    /// `Math.random`: any draw is the JS's; this one is the same every run): Mulberry32 seeded 1980 + the canvas's
    /// index.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let i = self.canvases.iter().position(|c| c.key == name)?;
        let mut g = Mulberry32::new(1980 + i as u32);
        self.draw_canvas_with(name, measure, &mut || g.next_f64())
    }
}

// ------------------------------------------------------------------------------------------------ the SR-71

impl Sr71 {
    /// The canvas textures the SR-71's decals name, in creation order (`sr71usaf`, `sr71star`, `sr71nac<nnn>`,
    /// `sr71ser<serial>`).
    pub fn canvas_names(&self) -> Vec<String> {
        names(&self.canvases)
    }

    /// The named decal as sr71model.js `txt` / `star` draw it. `None` for a name the SR-71 has not.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        // `txt(key, text, w, h, px, col = '#e9e9e2')`
        let txt = |x: &mut Ctx2d, w: f64, h: f64, text: &str, px: f64| {
            x.clear_rect(0.0, 0.0, w, h);
            x.set_font(&format!("bold {}px sans-serif", js_num_str(px)));
            x.set_text_align("center");
            x.set_text_baseline("middle");
            x.set_fill_style("#e9e9e2");
            x.fill_text(text, w / 2.0, h / 2.0 + px * 0.04);
        };
        draw_listed(&self.canvases, name, measure, |x, key, w, h| {
            if key == "sr71usaf" {
                txt(x, w, h, "U.S. AIR FORCE", 104.0);
            } else if key == "sr71star" {
                x.clear_rect(0.0, 0.0, w, h);
                draw_star_bar(x, w, h, false);
            } else if let Some(n) = key.strip_prefix("sr71nac") {
                txt(x, w, h, n, 96.0);
            } else if let Some(n) = key.strip_prefix("sr71ser") {
                txt(x, w, h, n, 100.0);
            } else {
                unreachable!("SR-71 canvas {key}")
            }
        })
    }
}

// ------------------------------------------------------------------------------------------------ the RUNAWAY

/// rwmodel.js `rwTex(text)`: the stencil `rwmark<text>`, cleared, then meshkit.js `drawRunawayMark`.
fn rw_draw(list: &[CanvasTex], name: &str, measure: &Measure) -> Option<Tape> {
    draw_listed(list, name, measure, |x, key, w, h| {
        x.clear_rect(0.0, 0.0, w, h);
        draw_runaway_mark(x, w, h, key.strip_prefix("rwmark").expect("an rwmark key"));
    })
}

macro_rules! runaway_canvases {
    ($($t:ty),*) => {$(
        impl $t {
            /// The canvas textures the model's decals name (its RUNAWAY stencil).
            pub fn canvas_names(&self) -> Vec<String> {
                names(&self.canvases)
            }
            /// The named stencil as the JS draws it. `None` for a name the model has not.
            pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
                rw_draw(&self.canvases, name, measure)
            }
        }
    )*};
}
runaway_canvases!(Shrike, Reaper, Shahed);
