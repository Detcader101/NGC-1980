//! `game/js/units/air/gaugekit.js`: the steam-gauge kit of the analog cockpits (the TOMCAT's; the dial idiom is the
//! Huey's): faces drawn on a 2D canvas, needles, drums, caption flags. Angles in degrees, clockwise from 12 o'clock.
//!
//! This is the worked example of a canvas port (crate `ngc-canvas`): each function makes the JS's calls on a
//! [`Ctx2d`] in the JS's order, and the golden (tools/golden/models/gaugekit.mjs) compares the tapes. `canvasTex`
//! itself (the canvas with its `CanvasTexture`) is the cockpit builders' (`Canvas` in meshkit.rs / hueycockpit.rs:
//! a name and a size).

use ngc_canvas::Ctx2d;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use std::f64::consts::PI;

pub const TAU: f64 = PI * 2.0;
pub const D2R: f64 = PI / 180.0;
pub const SANS: &str = "Arial, \"Liberation Sans\", Helvetica, sans-serif";
pub const MONO: &str = "Consolas, \"Liberation Mono\", monospace";

/// `clamp(v, a, b)`
pub fn clamp(v: f64, a: f64, b: f64) -> f64 {
    m::min(b, m::max(a, v))
}

/// `P2(R, r, a, cx = R, cy = R)`: the point at radius `r`, `a` degrees clockwise from 12, about (cx, cy).
pub fn p2_at(r: f64, a: f64, cx: f64, cy: f64) -> [f64; 2] {
    [cx + m::sin(a * D2R) * r, cy - m::cos(a * D2R) * r]
}

/// `P2(R, r, a)`: about the face's centre (R, R).
pub fn p2(big_r: f64, r: f64, a: f64) -> [f64; 2] {
    p2_at(r, a, big_r, big_r)
}

/// `txt(c, t, x, y, col, size, align = 'center', font = SANS, bold = true)`
#[allow(clippy::too_many_arguments)]
pub fn txt_full(c: &mut Ctx2d, t: &str, x: f64, y: f64, col: &str, size: f64, align: &str, font: &str, bold: bool) {
    c.set_fill_style(col);
    c.set_font(&format!("{}{}px {}", if bold { "bold " } else { "" }, js_num_str(m::round(size)), font));
    c.set_text_align(align);
    c.set_text_baseline("middle");
    c.fill_text(t, x, y);
}

/// `txt(c, t, x, y, col, size)`: centred, bold, sans.
pub fn txt(c: &mut Ctx2d, t: &str, x: f64, y: f64, col: &str, size: f64) {
    txt_full(c, t, x, y, col, size, "center", SANS, true);
}

/// `faceBg(c, W, col = '#0c0d0e')`
pub fn face_bg(c: &mut Ctx2d, w: f64, col: &str) {
    let r = w / 2.0;
    c.clear_rect(0.0, 0.0, w, w);
    c.set_fill_style(col);
    c.begin_path();
    c.arc(r, r, r, 0.0, TAU);
    c.fill();
}

/// `band(c, R, a0, a1, col, r, w)`: a coloured arc from `a0` to `a1` degrees.
pub fn band(c: &mut Ctx2d, big_r: f64, a0: f64, a1: f64, col: &str, r: f64, w: f64) {
    c.set_stroke_style(col);
    c.set_line_width(w);
    c.begin_path();
    c.arc(big_r, big_r, r, (a0 - 90.0) * D2R, (a1 - 90.0) * D2R);
    c.stroke();
}

/// `radial(c, R, a, col, r0, r1, w)`: a tick along the radius at `a` degrees.
pub fn radial(c: &mut Ctx2d, big_r: f64, a: f64, col: &str, r0: f64, r1: f64, w: f64) {
    let [x0, y0] = p2(big_r, r0, a);
    let [x1, y1] = p2(big_r, r1, a);
    c.set_stroke_style(col);
    c.set_line_width(w);
    c.begin_path();
    c.move_to(x0, y0);
    c.line_to(x1, y1);
    c.stroke();
}

/// `needle(c, R, a, len, col = '#f2f2ea', w = R * 0.07, tail = 0.2, cx = R, cy = R)`
#[allow(clippy::too_many_arguments)]
pub fn needle_full(c: &mut Ctx2d, big_r: f64, a: f64, len: f64, col: &str, w: f64, tail: f64, cx: f64, cy: f64) {
    c.save();
    c.translate(cx, cy);
    c.rotate(a * D2R);
    c.set_fill_style(col);
    c.begin_path();
    c.move_to(-w / 2.0, tail * big_r);
    c.line_to(-w * 0.32, -len * 0.8);
    c.line_to(0.0, -len);
    c.line_to(w * 0.32, -len * 0.8);
    c.line_to(w / 2.0, tail * big_r);
    c.close_path();
    c.fill();
    c.restore();
}

/// `needle(c, R, a, len)` with the defaults.
pub fn needle(c: &mut Ctx2d, big_r: f64, a: f64, len: f64) {
    needle_full(c, big_r, a, len, "#f2f2ea", big_r * 0.07, 0.2, big_r, big_r);
}

/// `hub(c, R, r = 0.09)`
pub fn hub(c: &mut Ctx2d, big_r: f64, r: f64) {
    c.set_fill_style("#2a2b2c");
    c.begin_path();
    c.arc(big_r, big_r, big_r * r, 0.0, TAU);
    c.fill();
    c.set_stroke_style("#666");
    c.set_line_width(1.0);
    c.stroke();
}

/// `offFlag(c, W, t = 'OFF', x = 0.3, y = 0.62, rot = -0.35)`: the red / white striped failure flag.
pub fn off_flag(c: &mut Ctx2d, big_w: f64, t: &str, x: f64, y: f64, rot: f64) {
    let big_r = big_w / 2.0;
    c.save();
    c.translate(big_w * x, big_w * y);
    c.rotate(rot);
    let (w, h) = (big_r * 0.62, big_r * 0.24);
    c.set_fill_style("#d82a18");
    c.fill_rect(-w / 2.0, -h / 2.0, w, h);
    c.set_stroke_style("#f4f0e0");
    c.set_line_width(big_r * 0.03);
    for i in -3..=3 {
        let i = i as f64;
        c.begin_path();
        c.move_to(i * w / 6.0 - h / 2.0, h / 2.0);
        c.line_to(i * w / 6.0 + h / 2.0, -h / 2.0);
        c.stroke();
    }
    c.set_fill_style("#111");
    c.fill_rect(-w * 0.32, -h * 0.36, w * 0.64, h * 0.72);
    txt(c, t, 0.0, 1.0, "#f4f0e0", h * 0.62);
    c.restore();
}

/// `barber(c, x, y, w, h)`: a barber pole (gear in transit, failure windows).
pub fn barber(c: &mut Ctx2d, x: f64, y: f64, w: f64, h: f64) {
    c.save();
    c.begin_path();
    c.rect(x, y, w, h);
    c.clip();
    c.set_fill_style("#f0ece0");
    c.fill_rect(x, y, w, h);
    c.set_fill_style("#c8281a");
    let mut i = -h;
    while i < w + h {
        c.begin_path();
        c.move_to(x + i, y + h);
        c.line_to(x + i + h * 0.35, y + h);
        c.line_to(x + i + h * 0.35 + h, y);
        c.line_to(x + i + h, y);
        c.fill();
        i += h * 0.7;
    }
    c.restore();
}

/// `lin(v0, a0, v1, a1)(v)`: a linear scale; needles stop just past the ends.
pub fn lin(v0: f64, a0: f64, v1: f64, a1: f64, v: f64) -> f64 {
    a0 + clamp((v - v0) / (v1 - v0), -0.02, 1.04) * (a1 - a0)
}

/// `dialFace`'s `o`: a standard round face. `map` is value -> angle.
pub struct DialFace<'a> {
    pub map: &'a dyn Fn(f64) -> f64,
    pub v0: f64,
    pub v1: f64,
    pub minor: f64,
    pub major: f64,
    /// `o.bands`: [from, to, colour]
    pub bands: &'a [(f64, f64, &'a str)],
    pub reds: &'a [f64],
    pub labels: &'a [(f64, &'a str)],
    /// `o.lr || 0.56`, `o.ls || 0.2`: a zero counts as absent, as in the JS
    pub lr: Option<f64>,
    pub ls: Option<f64>,
    /// `o.title`: lines separated by `|`
    pub title: Option<&'a str>,
    pub ty: Option<f64>,
    pub ts: Option<f64>,
}

/// `v || d` for a number: absent, zero and NaN give the default.
fn or(v: Option<f64>, d: f64) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => d,
    }
}

/// `dialFace(c, W, o)`: ticks, labels, coloured arcs, red radials, title.
pub fn dial_face(c: &mut Ctx2d, w: f64, o: &DialFace) {
    let r = w / 2.0;
    face_bg(c, w, "#0c0d0e");
    for &(va, vb, col) in o.bands {
        band(c, r, (o.map)(va), (o.map)(vb), col, r * 0.86, r * 0.09);
    }
    let mut v = o.v0;
    while v <= o.v1 + 1e-6 {
        let maj = (v / o.major - m::round(v / o.major)).abs() < 1e-4;
        radial(
            c,
            r,
            (o.map)(v),
            "#ecebe2",
            r * if maj { 0.74 } else { 0.82 },
            r * 0.93,
            if maj { r * 0.045 } else { r * 0.025 },
        );
        v += o.minor;
    }
    for &v in o.reds {
        radial(c, r, (o.map)(v), "#e8281a", r * 0.7, r * 0.96, r * 0.06);
    }
    for &(v, t) in o.labels {
        let [x, y] = p2(r, r * or(o.lr, 0.56), (o.map)(v));
        txt(c, t, x, y, "#ecebe2", r * or(o.ls, 0.2));
    }
    if let Some(title) = o.title.filter(|t| !t.is_empty()) {
        let lines: Vec<&str> = title.split('|').collect();
        let n = lines.len() as f64;
        for (i, t) in lines.iter().enumerate() {
            txt(c, t, r, r * or(o.ty, 1.36) + (i as f64 - (n - 1.0) / 2.0) * r * 0.15, "#cfcdc0", r * or(o.ts, 0.12));
        }
    }
}

/// `drum(c, x, y, w, h, value, digits, col = '#f2f2ea', bg = '#050505')`: a digit drum window (counters on
/// altimeters, fuel totalisers).
#[allow(clippy::too_many_arguments)]
pub fn drum(c: &mut Ctx2d, x: f64, y: f64, w: f64, h: f64, value: f64, digits: usize, col: &str, bg: &str) {
    c.set_fill_style(bg);
    c.fill_rect(x, y, w, h);
    c.set_stroke_style("#555");
    c.set_line_width(1.0);
    c.stroke_rect(x, y, w, h);
    // String(Math.max(0, Math.round(value))).padStart(digits, '0').slice(-digits)   (slice(-0) is the whole string)
    let mut s = js_num_str(m::max(0.0, m::round(value)));
    while s.len() < digits {
        s.insert(0, '0');
    }
    let s = if digits > 0 && s.len() > digits { s[s.len() - digits..].to_string() } else { s };
    let dw = w / digits as f64;
    for (i, ch) in s.chars().take(digits).enumerate() {
        txt_full(c, &ch.to_string(), x + dw * (i as f64 + 0.5), y + h / 2.0 + 1.0, col, h * 0.78, "center", SANS, true);
    }
}
