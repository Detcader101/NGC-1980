//! The ground vehicles' static 2D drawings as recorded calls (`ngc_canvas::Ctx2d`): every canvas a model's material
//! names carries its recipe ([`Draw`]) on its [`CanvasTex`]; [`draw_tex`] makes the JS's calls for it, in the JS's
//! order. Live faces (the wheeled instrument panels, the armour's gauges and the M21 panel) are [`Draw::Live`]: their
//! owner draws them from its state (`interior.rs`, `tankinterior.rs`).
//!
//! `Math.random` (modelkit's star chips and stencil wear, tankmodel's worn stencil dots, the panels' paint wear) is a
//! function the caller passes (`rnd`), called in the JS's order. [`draw_seeded`] gives a fixed generator per canvas
//! (Mulberry32 seeded `1980 + index`): the JS's draws come from an unseeded `Math.random`, so any draw is the JS's;
//! this one is the same every run.

use crate::modelkit::CanvasTex;
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use ngc_core::rng::Mulberry32;
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;
/// interior.js / tankinterior.js / armorstations.js `SANS`
pub const SANS: &str = "Arial, \"Liberation Sans\", Helvetica, sans-serif";

/// What is drawn on a canvas (the recipe of the JS function that made it).
#[derive(Clone, Debug, PartialEq)]
pub enum Draw {
    /// modelkit.js `starTex(ring)`: 60 chips (`Math.random`)
    Star { ring: bool },
    /// modelkit.js `stencilTex(text, w, h, color, font)`: 40 worn rectangles (`Math.random`)
    Stencil { text: String, color: String, font: String },
    /// tankmodel.js `stencil(text, w, h, color, font)`: a bridge cut, 400 worn dots (`Math.random`)
    TankStencil { text: String, color: String, font: String },
    /// tankmodel.js the MLC 60 bridge classification disc
    Mlc60,
    /// m113model.js `stencil(text, w, h)`: a bridge cut, no wear
    ApcStencil { text: String },
    /// civmodel.js `plate(text, bg, fg)`
    Plate { text: String, bg: String, fg: String },
    /// civmodel.js `lettering(text, color)`
    Lettering { text: String, color: String },
    /// cabin.js `glowTex()`: the lamp sprites' radial gradient
    Glow,
    /// armorstations.js `plate(parent, text, ..., fg, bg)`
    StationPlate { text: String, fg: String, bg: String },
    /// tankinterior.js `label(parent, text, w, h, ..., col, bg, px)`
    Label { text: String, col: String, bg: Option<String>, px: f64 },
    /// drawn by the model that owns it, from its state
    Live,
}

/// Every name in a model's list, in creation order.
pub fn names(list: &[CanvasTex]) -> Vec<String> {
    list.iter().map(|c| c.key.clone()).collect()
}

/// The named static canvas of `list`, drawn with `rnd` as `Math.random`. `None` for a name not in the list or a live
/// face (its owner draws it).
pub fn draw_listed(list: &[CanvasTex], name: &str, measure: &Measure, rnd: &mut dyn FnMut() -> f64) -> Option<Tape> {
    let t = list.iter().find(|c| c.key == name)?;
    if t.draw == Draw::Live {
        return None;
    }
    let mut x = Ctx2d::with_measure(t.width, t.height, measure.clone());
    draw_tex(&mut x, t, rnd);
    Some(x.into_tape())
}

/// [`draw_listed`] with a fixed generator per canvas: Mulberry32 seeded `1980 + its index in the list`.
pub fn draw_seeded(list: &[CanvasTex], name: &str, measure: &Measure) -> Option<Tape> {
    let i = list.iter().position(|c| c.key == name)?;
    let mut g = Mulberry32::new(1980 + i as u32);
    draw_listed(list, name, measure, &mut || g.next_f64())
}

/// The JS's calls for a static recipe on a canvas of the texture's size.
pub fn draw_tex(x: &mut Ctx2d, t: &CanvasTex, rnd: &mut dyn FnMut() -> f64) {
    let (w, h) = (t.width as f64, t.height as f64);
    match &t.draw {
        Draw::Star { ring } => star(x, w, h, *ring, rnd),
        Draw::Stencil { text, color, font } => stencil(x, w, h, text, color, font, rnd),
        Draw::TankStencil { text, color, font } => tank_stencil(x, w, h, text, color, font, rnd),
        Draw::Mlc60 => mlc60(x),
        Draw::ApcStencil { text } => apc_stencil(x, w, h, text),
        Draw::Plate { text, bg, fg } => plate(x, w, h, text, bg, fg),
        Draw::Lettering { text, color } => lettering(x, w, h, text, color),
        Draw::Glow => glow(x),
        Draw::StationPlate { text, fg, bg } => station_plate(x, w, h, text, fg, bg),
        Draw::Label { text, col, bg, px } => label(x, w, h, text, col, bg.as_deref(), *px),
        Draw::Live => {}
    }
}

/// modelkit.js `starTex(ring)`'s drawing: the white star (and its ring), then 60 chips cut out at random.
pub fn star(c: &mut Ctx2d, w: f64, h: f64, ring: bool, rnd: &mut dyn FnMut() -> f64) {
    c.clear_rect(0.0, 0.0, w, h);
    c.set_fill_style("#e6e2d2");
    c.set_global_alpha(0.9);
    let (r, cx, cy) = (w * 0.42, w / 2.0, h / 2.0 + w * 0.03);
    c.begin_path();
    for i in 0..10 {
        let fi = i as f64;
        let a = -PI / 2.0 + fi * PI / 5.0;
        let rr = if i % 2 != 0 { r * 0.382 } else { r };
        c.line_to(cx + m::cos(a) * rr, cy + m::sin(a) * rr);
    }
    c.close_path();
    c.fill();
    if ring {
        c.set_line_width(w * 0.035);
        c.set_stroke_style("#e6e2d2");
        c.begin_path();
        c.arc(cx, h / 2.0, w * 0.47, 0.0, PI * 2.0);
        c.stroke();
    }
    // weathering: chips
    c.set_global_composite_operation("destination-out");
    for _ in 0..60 {
        let a = rnd() * 0.5;
        c.set_global_alpha(a);
        c.begin_path();
        let (px, py, pr) = (rnd() * w, rnd() * h, rnd() * 6.0);
        c.arc(px, py, pr, 0.0, 7.0);
        c.fill();
    }
}

/// modelkit.js `stencilTex`'s drawing: the text centred, then 40 worn rectangles cut out at random.
pub fn stencil(c: &mut Ctx2d, w: f64, h: f64, text: &str, color: &str, font: &str, rnd: &mut dyn FnMut() -> f64) {
    c.clear_rect(0.0, 0.0, w, h);
    c.set_fill_style(color);
    c.set_font(font);
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text(text, w / 2.0, h / 2.0 + 2.0);
    c.set_global_composite_operation("destination-out");
    for _ in 0..40 {
        let a = rnd() * 0.6;
        c.set_global_alpha(a);
        let (px, py, pw, ph) = (rnd() * w, rnd() * h, rnd() * 5.0 + 1.0, rnd() * 3.0 + 1.0);
        c.fill_rect(px, py, pw, ph);
    }
}

/// tankmodel.js `stencil`'s drawing: the text, a 2 px bridge cut across the middle, 400 worn dots.
pub fn tank_stencil(c: &mut Ctx2d, w: f64, h: f64, text: &str, color: &str, font: &str, rnd: &mut dyn FnMut() -> f64) {
    c.set_font(font);
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.set_fill_style(color);
    // stencil bridges: draw then cut thin gaps
    c.fill_text(text, w / 2.0, h / 2.0 + 2.0);
    c.set_global_composite_operation("destination-out");
    c.fill_rect(0.0, h / 2.0 - 1.0, w, 2.0);
    for _ in 0..400 {
        let a = rnd() * 0.5;
        c.set_global_alpha(a);
        let (px, py) = (rnd() * w, rnd() * h);
        c.fill_rect(px, py, 2.0, 2.0); // worn
    }
}

/// tankmodel.js the bridge classification disc (MLC 60) on the right headlight guard.
pub fn mlc60(c: &mut Ctx2d) {
    c.set_fill_style("#d8b21c");
    c.begin_path();
    c.arc(32.0, 32.0, 30.0, 0.0, TAU);
    c.fill();
    c.set_stroke_style("#111");
    c.set_line_width(3.0);
    c.stroke();
    c.set_fill_style("#111");
    c.set_font("bold 30px Arial");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text("60", 32.0, 34.0);
}

/// m113model.js `stencil`'s drawing: the text and a 2 px bridge cut.
pub fn apc_stencil(c: &mut Ctx2d, w: f64, h: f64, text: &str) {
    c.set_font("bold 44px \"Courier New\", monospace");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.set_fill_style("#e4e0cc");
    c.fill_text(text, w / 2.0, h / 2.0 + 2.0);
    c.set_global_composite_operation("destination-out");
    c.fill_rect(0.0, h / 2.0 - 1.0, w, 2.0);
}

/// civmodel.js `plate`'s drawing: a number plate with a border.
pub fn plate(c: &mut Ctx2d, w: f64, h: f64, text: &str, bg: &str, fg: &str) {
    c.set_fill_style(bg);
    c.fill_rect(0.0, 0.0, w, h);
    c.set_stroke_style(fg);
    c.set_line_width(3.0);
    c.stroke_rect(3.0, 3.0, w - 6.0, h - 6.0);
    c.set_fill_style(fg);
    c.set_font("bold 40px \"Arial Narrow\", Arial, sans-serif");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text(text, w / 2.0, h / 2.0 + 2.0);
}

/// civmodel.js `lettering`'s drawing: a word on the bodywork.
pub fn lettering(c: &mut Ctx2d, w: f64, h: f64, text: &str, color: &str) {
    c.clear_rect(0.0, 0.0, w, h);
    c.set_fill_style(color);
    c.set_font("bold 62px Arial, sans-serif");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text(text, w / 2.0, h / 2.0 + 3.0);
}

/// cabin.js `glowTex()`: a white radial falloff, 64 x 64.
pub fn glow(c: &mut Ctx2d) {
    let g = c.create_radial_gradient(32.0, 32.0, 1.0, 32.0, 32.0, 31.0);
    c.add_color_stop(g, 0.0, "rgba(255,255,255,1)");
    c.add_color_stop(g, 0.25, "rgba(255,255,255,0.6)");
    c.add_color_stop(g, 1.0, "rgba(255,255,255,0)");
    c.set_fill_gradient(g);
    c.fill_rect(0.0, 0.0, 64.0, 64.0);
}

/// armorstations.js `plate`'s drawing (canvas 256 wide, `max(16, round(256 h / w))` high).
pub fn station_plate(c: &mut Ctx2d, w: f64, h: f64, text: &str, fg: &str, bg: &str) {
    c.set_fill_style(bg);
    c.fill_rect(0.0, 0.0, w, h);
    c.set_fill_style(fg);
    c.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(h * 0.55))));
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text(text, 128.0, h / 2.0);
}

/// tankinterior.js `txt(c, t, x, y, col, size, align = 'center', bold = true)`
#[allow(clippy::too_many_arguments)]
pub fn txt(c: &mut Ctx2d, t: &str, x: f64, y: f64, col: &str, size: f64, align: &str, bold: bool) {
    c.set_fill_style(col);
    c.set_font(&format!("{}{}px {SANS}", if bold { "bold " } else { "" }, js_num_str(m::round(size))));
    c.set_text_align(align);
    c.set_text_baseline("middle");
    c.fill_text(t, x, y);
}

/// tankinterior.js `label`'s drawing (the canvas 256 x `round(256 h / w)`).
pub fn label(c: &mut Ctx2d, w: f64, h: f64, text: &str, col: &str, bg: Option<&str>, px: f64) {
    if let Some(bg) = bg {
        c.set_fill_style(bg);
        c.fill_rect(0.0, 0.0, w, h);
    }
    txt(c, text, w / 2.0, h / 2.0, col, px, "center", true);
}

/// `canvas_names()` / `draw_canvas_with()` / `draw_canvas()` for a model whose canvases are all static (its
/// `canvases` list).
macro_rules! static_canvases {
    ($($t:ty),*) => {$(
        impl $t {
            /// Every canvas texture the model's materials name, in creation order.
            pub fn canvas_names(&self) -> Vec<String> {
                $crate::canvas::names(&self.canvases)
            }
            /// The named canvas as the JS draws it, `rnd` its `Math.random` (called in the JS's order). `None` for a
            /// name the model has not.
            pub fn draw_canvas_with(
                &self,
                name: &str,
                measure: &ngc_canvas::Measure,
                rnd: &mut dyn FnMut() -> f64,
            ) -> Option<ngc_canvas::Tape> {
                $crate::canvas::draw_listed(&self.canvases, name, measure, rnd)
            }
            /// [`Self::draw_canvas_with`] with a fixed generator per canvas ([`crate::canvas::draw_seeded`]). Every
            /// canvas is static: draw once after the build.
            pub fn draw_canvas(&self, name: &str, measure: &ngc_canvas::Measure) -> Option<ngc_canvas::Tape> {
                $crate::canvas::draw_seeded(&self.canvases, name, measure)
            }
        }
    )*};
}
static_canvases!(
    crate::m151model::M151,
    crate::m35model::M35,
    crate::tankmodel::Tank,
    crate::m113model::Apc,
    crate::civmodel::Civ,
    crate::armorstations::Stations
);
