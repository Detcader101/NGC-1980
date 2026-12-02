//! A recorded 2D drawing into pixels.
//!
//! `ngc_canvas::Tape` is the list of Canvas 2D calls a ported drawing function made. [`rasterise`] replays it as a
//! browser's canvas would and gives back RGBA pixels (not premultiplied: what three.js uploads from a canvas).
//! The rasteriser is tiny-skia (a Rust port of the part of Skia a canvas uses: Chrome's own 2D back end); text is
//! set in the machine's fonts ([`Fonts`]), found by the family names in the `font` string as a browser finds them.
//!
//! **This is not a bit-for-bit copy of Chrome's canvas** and is not tested as one: antialiasing, font hinting and
//! text shaping differ in the last grey level and the last fraction of a pixel. What is tested: the calls (the tape,
//! against the JS, in `ngc-canvas` and the model crates) and that each call lands where the canvas rules say
//! (tests/draw.rs). What a browser does and this does not is listed in [`Raster::notes`] when a tape asks for it:
//! `shadowBlur`, `filter`, radial gradients between two different centres or with a larger start circle.

pub mod css;
pub mod fonts;
pub mod png;

pub use fonts::Fonts;
pub use png::png_bytes;

use css::FontSpec;
use ngc_canvas::{Measure, Op, Pixels, Style, Tape};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::Arc;
use tiny_skia as sk;

/// What [`rasterise`] made.
pub struct Raster {
    pub pixels: Pixels,
    /// What the tape asked for that was not drawn as a browser would (each kind once), and text with no font.
    pub notes: Vec<String>,
}

/// `measureText` on these fonts, for `ngc_canvas::Ctx2d::with_measure`.
pub fn measure_fn(fonts: Arc<Fonts>) -> Measure {
    Arc::new(move |font: &str, text: &str| fonts.measure(font, text))
}

// ---- 2 x 3 matrices as the canvas writes them: x' = a x + c y + e, y' = b x + d y + f
type M = [f64; 6];
const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `m` after `n`: the canvas's `ctm = ctm x n`.
fn mul(m: &M, n: &M) -> M {
    [
        m[0] * n[0] + m[2] * n[1],
        m[1] * n[0] + m[3] * n[1],
        m[0] * n[2] + m[2] * n[3],
        m[1] * n[2] + m[3] * n[3],
        m[0] * n[4] + m[2] * n[5] + m[4],
        m[1] * n[4] + m[3] * n[5] + m[5],
    ]
}
fn apply(m: &M, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}
fn invert(m: &M) -> Option<M> {
    let det = m[0] * m[3] - m[1] * m[2];
    if !(det.is_finite() && det.abs() > 1e-12) {
        return None;
    }
    let (a, b, c, d) = (m[3] / det, -m[1] / det, -m[2] / det, m[0] / det);
    Some([a, b, c, d, -(a * m[4] + c * m[5]), -(b * m[4] + d * m[5])])
}
fn sk_t(m: &M) -> sk::Transform {
    sk::Transform::from_row(m[0] as f32, m[1] as f32, m[2] as f32, m[3] as f32, m[4] as f32, m[5] as f32)
}

// ---- the current path, in device space (a canvas transforms points as they are added)
#[derive(Clone, Copy)]
enum Seg {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

#[derive(Default, Clone)]
struct PathB {
    segs: Vec<Seg>,
    start: Option<(f64, f64)>,
    cur: Option<(f64, f64)>,
}

impl PathB {
    fn move_to(&mut self, p: (f64, f64)) {
        self.segs.push(Seg::Move(p.0, p.1));
        self.start = Some(p);
        self.cur = Some(p);
    }
    /// With no subpath yet a line starts one, as the canvas rules say.
    fn line_to(&mut self, p: (f64, f64)) {
        if self.cur.is_none() {
            self.move_to(p);
        } else {
            self.segs.push(Seg::Line(p.0, p.1));
            self.cur = Some(p);
        }
    }
    fn quad_to(&mut self, c: (f64, f64), p: (f64, f64)) {
        if self.cur.is_none() {
            self.move_to(c);
        }
        self.segs.push(Seg::Quad(c.0, c.1, p.0, p.1));
        self.cur = Some(p);
    }
    fn cubic_to(&mut self, c1: (f64, f64), c2: (f64, f64), p: (f64, f64)) {
        if self.cur.is_none() {
            self.move_to(c1);
        }
        self.segs.push(Seg::Cubic(c1.0, c1.1, c2.0, c2.1, p.0, p.1));
        self.cur = Some(p);
    }
    /// Closes the subpath; the next one starts at its first point.
    fn close(&mut self) {
        if self.cur.is_some() {
            self.segs.push(Seg::Close);
            self.cur = self.start;
        }
    }
    /// The path for the rasteriser, its points taken through `m` if given (device space back to user space).
    fn to_sk(&self, m: Option<&M>) -> Option<sk::Path> {
        let t = |x: f64, y: f64| -> (f32, f32) {
            let (x, y) = m.map_or((x, y), |m| apply(m, x, y));
            (x as f32, y as f32)
        };
        let mut b = sk::PathBuilder::new();
        let mut after_close: Option<(f64, f64)> = None;
        let mut first = None;
        for s in &self.segs {
            // a segment after closePath continues from the closed subpath's first point
            if let (Some(p), false) = (after_close, matches!(s, Seg::Move(..))) {
                let (x, y) = t(p.0, p.1);
                b.move_to(x, y);
            }
            after_close = None;
            match *s {
                Seg::Move(x, y) => {
                    first = Some((x, y));
                    let (x, y) = t(x, y);
                    b.move_to(x, y);
                }
                Seg::Line(x, y) => {
                    let (x, y) = t(x, y);
                    b.line_to(x, y);
                }
                Seg::Quad(cx, cy, x, y) => {
                    let ((cx, cy), (x, y)) = (t(cx, cy), t(x, y));
                    b.quad_to(cx, cy, x, y);
                }
                Seg::Cubic(ax, ay, bx, by, x, y) => {
                    let ((ax, ay), (bx, by), (x, y)) = (t(ax, ay), t(bx, by), t(x, y));
                    b.cubic_to(ax, ay, bx, by, x, y);
                }
                Seg::Close => {
                    b.close();
                    after_close = first;
                }
            }
        }
        b.finish()
    }
}

/// An elliptical arc as cubic Beziers in user space: its first point and the curves. Angles as the canvas reads
/// them (clockwise on a y-down canvas from +x); the sweep is normalised as the canvas rules say.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn arc_curves(
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    rot: f64,
    a0: f64,
    a1: f64,
    ccw: bool,
) -> ((f64, f64), Vec<((f64, f64), (f64, f64), (f64, f64))>) {
    let tau = 2.0 * PI;
    let sweep = if !ccw {
        if a1 - a0 >= tau { tau } else { (a1 - a0).rem_euclid(tau) }
    } else if a0 - a1 >= tau {
        -tau
    } else {
        -(a0 - a1).rem_euclid(tau)
    };
    let (cr, sr) = (rot.cos(), rot.sin());
    let at = |a: f64| -> (f64, f64) {
        let (x, y) = (rx * a.cos(), ry * a.sin());
        (cx + x * cr - y * sr, cy + x * sr + y * cr)
    };
    // the derivative with respect to the angle, for the control points
    let d = |a: f64| -> (f64, f64) {
        let (x, y) = (-rx * a.sin(), ry * a.cos());
        (x * cr - y * sr, x * sr + y * cr)
    };
    let n = ((sweep.abs() / (PI / 2.0)).ceil() as usize).max(1);
    let step = sweep / n as f64;
    let k = 4.0 / 3.0 * (step / 4.0).tan();
    let mut curves = Vec::with_capacity(n);
    for i in 0..n {
        let (t0, t1) = (a0 + step * i as f64, a0 + step * (i + 1) as f64);
        let (p0, p1, d0, d1) = (at(t0), at(t1), d(t0), d(t1));
        curves.push(((p0.0 + k * d0.0, p0.1 + k * d0.1), (p1.0 - k * d1.0, p1.1 - k * d1.1), p1));
    }
    (at(a0), curves)
}

#[derive(Clone)]
enum Src {
    Color([f32; 4]),
    Gradient(usize),
}

enum GradKind {
    Linear([f64; 4]),
    Radial([f64; 6]),
}
struct Grad {
    kind: GradKind,
    stops: Vec<(f64, [f32; 4])>,
}

#[derive(Clone)]
struct State {
    ctm: M,
    fill: Src,
    stroke: Src,
    line_width: f64,
    cap: sk::LineCap,
    join: sk::LineJoin,
    miter: f64,
    dash: Vec<f64>,
    dash_offset: f64,
    font: FontSpec,
    align: String,
    baseline: String,
    alpha: f64,
    blend: sk::BlendMode,
    clip: Option<Arc<sk::Mask>>,
    smoothing: bool,
}

struct Run<'a> {
    pm: sk::Pixmap,
    st: State,
    stack: Vec<State>,
    path: PathB,
    grads: Vec<Grad>,
    fonts: &'a Fonts,
    notes: &'a mut Vec<String>,
    cache: &'a mut Sources,
}

/// The pictures of source canvases already rasterised, by the tape's address; each entry holds its tape, so the
/// address cannot be given to another tape while the entry lives.
type Sources = HashMap<usize, (Arc<Tape>, Option<Arc<sk::Pixmap>>)>;

/// Pictures of the canvases other canvases draw from (`drawImage(canvas, ...)`), kept from one [`rasterise_cached`]
/// to the next: a gauge whose static face is drawn once and then copied under the needle at every redraw pays
/// for the face once. It grows by one picture per distinct source tape and never forgets: use one per set of
/// long-lived sources.
#[derive(Default)]
pub struct RasterCache {
    sources: Sources,
}

fn sk_color(c: [f32; 4], alpha: f64) -> sk::Color {
    sk::Color::from_rgba(c[0], c[1], c[2], (c[3] as f64 * alpha).clamp(0.0, 1.0) as f32)
        .unwrap_or(sk::Color::TRANSPARENT)
}

/// Blend modes that change the canvas outside the shape drawn too (a browser composites the whole clip region).
fn unbounded(b: sk::BlendMode) -> bool {
    use sk::BlendMode as B;
    matches!(b, B::Source | B::SourceIn | B::SourceOut | B::DestinationIn | B::DestinationAtop | B::Clear)
}

impl Run<'_> {
    fn note(&mut self, what: &str) {
        if !self.notes.iter().any(|n| n == what) {
            self.notes.push(what.to_string());
        }
    }

    /// The paint for a style. `local` is the transform from the style's space (user space when it was painted) to
    /// the space the shape is handed over in.
    fn paint(&mut self, src: &Src, local: &M) -> Option<sk::Paint<'static>> {
        let mut p = sk::Paint { anti_alias: true, ..sk::Paint::default() };
        match src {
            Src::Color(c) => p.set_color(sk_color(*c, self.st.alpha)),
            Src::Gradient(i) => {
                let g = self.grads.get(*i)?;
                let mut stops = g.stops.clone();
                stops.sort_by(|a, b| a.0.total_cmp(&b.0)); // stable: equal offsets keep the order they were added in
                if stops.is_empty() {
                    return None; // a gradient with no stops paints nothing
                }
                let alpha = self.st.alpha;
                let stop = |o: f64, c: [f32; 4]| sk::GradientStop::new(o.clamp(0.0, 1.0) as f32, sk_color(c, alpha));
                let pt = |x: f64, y: f64| sk::Point::from_xy(x as f32, y as f32);
                let shader = match g.kind {
                    GradKind::Linear([x0, y0, x1, y1]) => {
                        if x0 == x1 && y0 == y1 {
                            return None; // the canvas rule: a zero-length linear gradient paints nothing
                        }
                        let s = stops.iter().map(|&(o, c)| stop(o, c)).collect();
                        sk::LinearGradient::new(pt(x0, y0), pt(x1, y1), s, sk::SpreadMode::Pad, sk_t(local))
                    }
                    GradKind::Radial([x0, y0, r0, x1, y1, r1]) => {
                        if x0 == x1 && y0 == y1 && r0 == r1 {
                            return None;
                        }
                        let mut note = None;
                        if x0 != x1 || y0 != y1 {
                            note = Some("a radial gradient between two centres: drawn about the end circle only");
                        } else if r0 > r1 {
                            note = Some("a radial gradient whose start circle is the larger: drawn outwards");
                        }
                        // concentric circles: the ramp runs from r0 to r1; inside r0 the first colour holds
                        let (lo, hi) = if r0 <= r1 { (r0, r1) } else { (r1, r0) };
                        let mut s: Vec<sk::GradientStop> = Vec::new();
                        let ordered: Vec<(f64, [f32; 4])> = if r0 <= r1 {
                            stops.clone()
                        } else {
                            stops.iter().rev().map(|&(o, c)| (1.0 - o, c)).collect()
                        };
                        if lo > 0.0 {
                            s.push(stop(0.0, ordered[0].1));
                        }
                        for &(o, c) in &ordered {
                            s.push(stop((lo + o * (hi - lo)) / hi, c));
                        }
                        if let Some(n) = note {
                            self.note(n);
                        }
                        sk::RadialGradient::new(pt(x1, y1), pt(x1, y1), hi as f32, s, sk::SpreadMode::Pad, sk_t(local))
                    }
                };
                p.shader = shader?;
            }
        }
        Some(p)
    }

    /// Draws with the current blend mode: straight onto the canvas, or through a layer for the modes that also
    /// change what lies outside the shape.
    fn composite(&mut self, draw: impl FnOnce(&mut sk::Pixmap, sk::BlendMode, Option<&sk::Mask>)) {
        let clip = self.st.clip.clone();
        if unbounded(self.st.blend) {
            let Some(mut layer) = sk::Pixmap::new(self.pm.width(), self.pm.height()) else { return };
            draw(&mut layer, sk::BlendMode::SourceOver, None);
            let pp = sk::PixmapPaint { opacity: 1.0, blend_mode: self.st.blend, quality: sk::FilterQuality::Nearest };
            self.pm.draw_pixmap(0, 0, layer.as_ref(), &pp, sk::Transform::identity(), clip.as_deref());
        } else {
            draw(&mut self.pm, self.st.blend, clip.as_deref());
        }
    }

    fn fill_path(&mut self, path: &PathB, src: &Src) {
        let Some(sp) = path.to_sk(None) else { return };
        let ctm = self.st.ctm;
        let Some(paint) = self.paint(src, &ctm) else { return };
        self.composite(|pm, blend, clip| {
            let paint = sk::Paint { blend_mode: blend, ..paint };
            pm.fill_path(&sp, &paint, sk::FillRule::Winding, sk::Transform::identity(), clip);
        });
    }

    fn stroke_path(&mut self, path: &PathB, src: &Src) {
        // the pen is in user space: take the path back there and stroke under the transform, so that a scaled
        // canvas scales the line's width with it
        let ctm = self.st.ctm;
        let Some(inv) = invert(&ctm) else { return };
        let Some(sp) = path.to_sk(Some(&inv)) else { return };
        let Some(paint) = self.paint(src, &ID) else { return };
        let mut stroke = sk::Stroke {
            width: self.st.line_width as f32,
            miter_limit: self.st.miter as f32,
            line_cap: self.st.cap,
            line_join: self.st.join,
            dash: None,
        };
        if !self.st.dash.is_empty() && self.st.dash.iter().any(|&d| d > 0.0) {
            // an odd list repeats itself, as the canvas rules say
            let mut d: Vec<f32> = self.st.dash.iter().map(|&v| v as f32).collect();
            if d.len() % 2 == 1 {
                d.extend(d.clone());
            }
            stroke.dash = sk::StrokeDash::new(d, self.st.dash_offset as f32);
        }
        self.composite(|pm, blend, clip| {
            let paint = sk::Paint { blend_mode: blend, ..paint };
            pm.stroke_path(&sp, &paint, &stroke, sk_t(&ctm), clip);
        });
    }

    fn rect_path(&self, x: f64, y: f64, w: f64, h: f64) -> PathB {
        let m = &self.st.ctm;
        let mut p = PathB::default();
        p.move_to(apply(m, x, y));
        p.line_to(apply(m, x + w, y));
        p.line_to(apply(m, x + w, y + h));
        p.line_to(apply(m, x, y + h));
        p.close();
        p
    }

    fn arc(&mut self, x: f64, y: f64, rx: f64, ry: f64, rot: f64, a0: f64, a1: f64, ccw: bool) {
        if ![x, y, rx, ry, rot, a0, a1].iter().all(|v| v.is_finite()) {
            return;
        }
        if rx < 0.0 || ry < 0.0 {
            self.note("an arc with a negative radius (a browser throws): skipped");
            return;
        }
        let m = self.st.ctm;
        let (start, curves) = arc_curves(x, y, rx, ry, rot, a0, a1, ccw);
        self.path.line_to(apply(&m, start.0, start.1));
        for (c1, c2, p) in curves {
            self.path.cubic_to(apply(&m, c1.0, c1.1), apply(&m, c2.0, c2.1), apply(&m, p.0, p.1));
        }
    }

    fn text(&mut self, text: &str, x: f64, y: f64, max_width: Option<f64>, stroke: bool) {
        if !(x.is_finite() && y.is_finite()) || max_width.is_some_and(|w| w.is_nan() || w <= 0.0) {
            return;
        }
        let spec = self.st.font.clone();
        let fonts = self.fonts;
        let Some(l) = fonts.layout(&spec, text) else {
            self.note("text with no font installed: not drawn");
            return;
        };
        // a line wider than maxWidth is condensed to fit
        let squeeze = max_width.filter(|&w| l.width > w).map_or(1.0, |w| w / l.width);
        let width = l.width * squeeze;
        let left = match self.st.align.as_str() {
            "center" => x - width / 2.0,
            "right" | "end" => x - width,
            _ => x,
        };
        // The baseline. Chrome places 'top', 'middle' and 'bottom' on the em box (Blink's TextMetrics::GetFontBaseline
        // with NormalizedTypoAscentAndDescent), and upright text on a whole pixel row (no vertical subpixel
        // positioning). Checked against Chrome 156 with tools/canvas-ab.mjs: the line metrics instead of the em box
        // put 26 px lettering a pixel low.
        let base = match self.st.baseline.as_str() {
            "top" => y + l.em_ascent,
            "hanging" => y + l.ascent * 0.8,
            "middle" => y + (l.em_ascent - l.em_descent) / 2.0,
            "bottom" => y - l.em_descent,
            "ideographic" => y - l.descent,
            _ => y,
        };
        let m = self.st.ctm;
        let base =
            if m[1] == 0.0 && m[2] == 0.0 && m[3] != 0.0 { ((m[3] * base + m[5]).round() - m[5]) / m[3] } else { base };
        struct Out<'p> {
            path: &'p mut PathB,
            m: M,
        }
        impl ttf_parser::OutlineBuilder for Out<'_> {
            fn move_to(&mut self, x: f32, y: f32) {
                self.path.move_to(apply(&self.m, x as f64, y as f64));
            }
            fn line_to(&mut self, x: f32, y: f32) {
                self.path.line_to(apply(&self.m, x as f64, y as f64));
            }
            fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
                self.path.quad_to(apply(&self.m, x1 as f64, y1 as f64), apply(&self.m, x as f64, y as f64));
            }
            fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
                let m = &self.m;
                self.path.cubic_to(
                    apply(m, x1 as f64, y1 as f64),
                    apply(m, x2 as f64, y2 as f64),
                    apply(m, x as f64, y as f64),
                );
            }
            fn close(&mut self) {
                self.path.close();
            }
        }
        let mut glyphs = PathB::default();
        for &(g, gx) in &l.glyphs {
            // font units (y up) -> user space at the pen -> device space
            let to_user: M = [l.scale * squeeze, 0.0, 0.0, -l.scale, left + gx * squeeze, base];
            let mut out = Out { path: &mut glyphs, m: mul(&self.st.ctm, &to_user) };
            l.face.outline_glyph(g, &mut out);
        }
        if l.fake_bold {
            self.note("bold text in a family with no bold face: drawn regular");
        }
        if glyphs.segs.is_empty() {
            return;
        }
        let src = if stroke { self.st.stroke.clone() } else { self.st.fill.clone() };
        if stroke {
            self.stroke_path(&glyphs, &src);
        } else {
            self.fill_path(&glyphs, &src);
        }
    }

    fn draw_image(&mut self, source: &Arc<Tape>, a: &[f64]) {
        if !a.iter().all(|v| v.is_finite()) {
            return;
        }
        let key = Arc::as_ptr(source) as usize;
        if !self.cache.contains_key(&key) {
            let img = run(source, self.fonts, self.notes, self.cache).map(Arc::new);
            self.cache.insert(key, (source.clone(), img));
        }
        let Some(img) = self.cache.get(&key).and_then(|(_, img)| img.clone()) else { return };
        let (iw, ih) = (img.width() as f64, img.height() as f64);
        let (sx, sy, sw, sh, dx, dy, dw, dh) = match *a {
            [dx, dy] => (0.0, 0.0, iw, ih, dx, dy, iw, ih),
            [dx, dy, dw, dh] => (0.0, 0.0, iw, ih, dx, dy, dw, dh),
            [sx, sy, sw, sh, dx, dy, dw, dh] => (sx, sy, sw, sh, dx, dy, dw, dh),
            _ => return,
        };
        if sw == 0.0 || sh == 0.0 || dw == 0.0 || dh == 0.0 {
            return;
        }
        // source pixels -> user space, then the canvas's transform
        let local: M = [dw / sw, 0.0, 0.0, dh / sh, dx - sx * dw / sw, dy - sy * dh / sh];
        let to_device = mul(&self.st.ctm, &local);
        let exact = to_device[0] == 1.0 && to_device[3] == 1.0 && to_device[1] == 0.0 && to_device[2] == 0.0;
        let whole = to_device[4].fract() == 0.0 && to_device[5].fract() == 0.0;
        let quality = if !self.st.smoothing || (exact && whole) {
            sk::FilterQuality::Nearest
        } else {
            sk::FilterQuality::Bilinear
        };
        let dest = self.rect_path(dx, dy, dw, dh);
        let Some(sp) = dest.to_sk(None) else { return };
        let alpha = self.st.alpha as f32;
        self.composite(|pm, blend, clip| {
            let shader = sk::Pattern::new(img.as_ref().as_ref(), sk::SpreadMode::Pad, quality, alpha, sk_t(&to_device));
            let paint = sk::Paint { shader, blend_mode: blend, anti_alias: !(exact && whole), ..sk::Paint::default() };
            pm.fill_path(&sp, &paint, sk::FillRule::Winding, sk::Transform::identity(), clip);
        });
    }

    fn put_image_data(&mut self, p: &Pixels, x: f64, y: f64) {
        if !(x.is_finite() && y.is_finite()) {
            return;
        }
        // straight into the bitmap: no transform, no clip, no blending
        let (x0, y0) = (x.trunc() as i64, y.trunc() as i64);
        let (w, h) = (self.pm.width() as i64, self.pm.height() as i64);
        let px = self.pm.pixels_mut();
        for row in 0..p.height as i64 {
            for col in 0..p.width as i64 {
                let (tx, ty) = (x0 + col, y0 + row);
                if tx < 0 || ty < 0 || tx >= w || ty >= h {
                    continue;
                }
                let i = ((row * p.width as i64 + col) * 4) as usize;
                let c = sk::ColorU8::from_rgba(p.data[i], p.data[i + 1], p.data[i + 2], p.data[i + 3]);
                px[(ty * w + tx) as usize] = c.premultiply();
            }
        }
    }

    fn op(&mut self, op: &Op) {
        match op {
            Op::Save => self.stack.push(self.st.clone()),
            Op::Restore => {
                if let Some(s) = self.stack.pop() {
                    self.st = s;
                }
            }
            Op::Translate(x, y) => {
                if x.is_finite() && y.is_finite() {
                    self.st.ctm = mul(&self.st.ctm, &[1.0, 0.0, 0.0, 1.0, *x, *y]);
                }
            }
            Op::Rotate(a) => {
                if a.is_finite() {
                    let (s, c) = a.sin_cos();
                    self.st.ctm = mul(&self.st.ctm, &[c, s, -s, c, 0.0, 0.0]);
                }
            }
            Op::Scale(x, y) => {
                if x.is_finite() && y.is_finite() {
                    self.st.ctm = mul(&self.st.ctm, &[*x, 0.0, 0.0, *y, 0.0, 0.0]);
                }
            }
            Op::SetTransform(m) => {
                if m.iter().all(|v| v.is_finite()) {
                    self.st.ctm = *m;
                }
            }
            Op::FillStyle(s) => match s {
                Style::Color(c) => {
                    if let Some(c) = css::color(c) {
                        self.st.fill = Src::Color(c);
                    }
                }
                Style::Gradient(i) => self.st.fill = Src::Gradient(*i),
            },
            Op::StrokeStyle(s) => match s {
                Style::Color(c) => {
                    if let Some(c) = css::color(c) {
                        self.st.stroke = Src::Color(c);
                    }
                }
                Style::Gradient(i) => self.st.stroke = Src::Gradient(*i),
            },
            // (a canvas ignores a value that is not a positive finite number)
            Op::LineWidth(w) => {
                if w.is_finite() && *w > 0.0 {
                    self.st.line_width = *w;
                }
            }
            Op::LineCap(s) => match s.as_str() {
                "butt" => self.st.cap = sk::LineCap::Butt,
                "round" => self.st.cap = sk::LineCap::Round,
                "square" => self.st.cap = sk::LineCap::Square,
                _ => {}
            },
            Op::LineJoin(s) => match s.as_str() {
                "miter" => self.st.join = sk::LineJoin::Miter,
                "round" => self.st.join = sk::LineJoin::Round,
                "bevel" => self.st.join = sk::LineJoin::Bevel,
                _ => {}
            },
            Op::MiterLimit(v) => {
                if v.is_finite() && *v > 0.0 {
                    self.st.miter = *v;
                }
            }
            Op::SetLineDash(d) => {
                if d.iter().all(|v| v.is_finite() && *v >= 0.0) {
                    self.st.dash = d.clone();
                }
            }
            Op::LineDashOffset(v) => {
                if v.is_finite() {
                    self.st.dash_offset = *v;
                }
            }
            Op::Font(s) => {
                if let Some(f) = css::font(s) {
                    self.st.font = f;
                }
            }
            Op::TextAlign(s) => {
                if matches!(s.as_str(), "start" | "end" | "left" | "right" | "center") {
                    self.st.align = s.clone();
                }
            }
            Op::TextBaseline(s) => {
                if matches!(s.as_str(), "top" | "hanging" | "middle" | "alphabetic" | "ideographic" | "bottom") {
                    self.st.baseline = s.clone();
                }
            }
            Op::GlobalAlpha(a) => {
                if a.is_finite() && (0.0..=1.0).contains(a) {
                    self.st.alpha = *a;
                }
            }
            Op::GlobalCompositeOperation(s) => {
                use sk::BlendMode as B;
                let b = match s.as_str() {
                    "source-over" => Some(B::SourceOver),
                    "source-in" => Some(B::SourceIn),
                    "source-out" => Some(B::SourceOut),
                    "source-atop" => Some(B::SourceAtop),
                    "destination-over" => Some(B::DestinationOver),
                    "destination-in" => Some(B::DestinationIn),
                    "destination-out" => Some(B::DestinationOut),
                    "destination-atop" => Some(B::DestinationAtop),
                    "lighter" => Some(B::Plus),
                    "copy" => Some(B::Source),
                    "xor" => Some(B::Xor),
                    "multiply" => Some(B::Multiply),
                    "screen" => Some(B::Screen),
                    "overlay" => Some(B::Overlay),
                    "darken" => Some(B::Darken),
                    "lighten" => Some(B::Lighten),
                    _ => None,
                };
                if let Some(b) = b {
                    self.st.blend = b;
                }
            }
            Op::ShadowBlur(v) => {
                if *v > 0.0 {
                    self.note("shadowBlur: shadows are not drawn");
                }
            }
            Op::ShadowColor(_) => {}
            Op::ImageSmoothingEnabled(b) => self.st.smoothing = *b,
            Op::Filter(s) => {
                if !s.is_empty() && s != "none" {
                    self.note("filter: canvas filters are not applied");
                }
            }
            Op::BeginPath => self.path = PathB::default(),
            Op::ClosePath => self.path.close(),
            Op::MoveTo(x, y) => {
                if x.is_finite() && y.is_finite() {
                    self.path.move_to(apply(&self.st.ctm, *x, *y));
                }
            }
            Op::LineTo(x, y) => {
                if x.is_finite() && y.is_finite() {
                    self.path.line_to(apply(&self.st.ctm, *x, *y));
                }
            }
            Op::Arc { x, y, r, a0, a1, ccw } => self.arc(*x, *y, *r, *r, 0.0, *a0, *a1, *ccw),
            Op::Ellipse { x, y, rx, ry, rot, a0, a1, ccw } => self.arc(*x, *y, *rx, *ry, *rot, *a0, *a1, *ccw),
            Op::Rect(x, y, w, h) => {
                if [x, y, w, h].iter().all(|v| v.is_finite()) {
                    let m = self.st.ctm;
                    self.path.move_to(apply(&m, *x, *y));
                    self.path.line_to(apply(&m, x + w, *y));
                    self.path.line_to(apply(&m, x + w, y + h));
                    self.path.line_to(apply(&m, *x, y + h));
                    self.path.close();
                }
            }
            Op::RoundRect(x, y, w, h, r) => {
                if [x, y, w, h, r].iter().all(|v| v.is_finite()) && *r >= 0.0 {
                    let (x, y, w, h) = (*x, *y, *w, *h);
                    let r = r.min(w.abs() / 2.0).min(h.abs() / 2.0);
                    let m = self.st.ctm;
                    self.path.move_to(apply(&m, x + r, y));
                    self.path.line_to(apply(&m, x + w - r, y));
                    self.arc(x + w - r, y + r, r, r, 0.0, -PI / 2.0, 0.0, false);
                    self.path.line_to(apply(&m, x + w, y + h - r));
                    self.arc(x + w - r, y + h - r, r, r, 0.0, 0.0, PI / 2.0, false);
                    self.path.line_to(apply(&m, x + r, y + h));
                    self.arc(x + r, y + h - r, r, r, 0.0, PI / 2.0, PI, false);
                    self.path.line_to(apply(&m, x, y + r));
                    self.arc(x + r, y + r, r, r, 0.0, PI, PI * 1.5, false);
                    self.path.close();
                }
            }
            Op::QuadraticCurveTo(cx, cy, x, y) => {
                if [cx, cy, x, y].iter().all(|v| v.is_finite()) {
                    let m = self.st.ctm;
                    self.path.quad_to(apply(&m, *cx, *cy), apply(&m, *x, *y));
                }
            }
            Op::BezierCurveTo(ax, ay, bx, by, x, y) => {
                if [ax, ay, bx, by, x, y].iter().all(|v| v.is_finite()) {
                    let m = self.st.ctm;
                    self.path.cubic_to(apply(&m, *ax, *ay), apply(&m, *bx, *by), apply(&m, *x, *y));
                }
            }
            Op::Fill => {
                let (path, src) = (self.path.clone(), self.st.fill.clone());
                self.fill_path(&path, &src);
            }
            Op::Stroke => {
                let (path, src) = (self.path.clone(), self.st.stroke.clone());
                self.stroke_path(&path, &src);
            }
            Op::Clip => {
                let (w, h) = (self.pm.width(), self.pm.height());
                let Some(mut mask) = self.st.clip.as_deref().cloned().or_else(|| {
                    // no clip yet: the whole canvas
                    let mut m = sk::Mask::new(w, h)?;
                    m.data_mut().fill(255);
                    Some(m)
                }) else {
                    return;
                };
                match self.path.to_sk(None) {
                    Some(p) => mask.intersect_path(&p, sk::FillRule::Winding, true, sk::Transform::identity()),
                    None => mask.clear(), // an empty path clips everything away
                }
                self.st.clip = Some(Arc::new(mask));
            }
            Op::FillRect(x, y, w, h) => {
                if [x, y, w, h].iter().all(|v| v.is_finite()) && *w != 0.0 && *h != 0.0 {
                    let (path, src) = (self.rect_path(*x, *y, *w, *h), self.st.fill.clone());
                    self.fill_path(&path, &src);
                }
            }
            Op::StrokeRect(x, y, w, h) => {
                if [x, y, w, h].iter().all(|v| v.is_finite()) && (*w != 0.0 || *h != 0.0) {
                    let (path, src) = (self.rect_path(*x, *y, *w, *h), self.st.stroke.clone());
                    self.stroke_path(&path, &src);
                }
            }
            Op::ClearRect(x, y, w, h) => {
                if [x, y, w, h].iter().all(|v| v.is_finite()) && *w != 0.0 && *h != 0.0 {
                    let path = self.rect_path(*x, *y, *w, *h);
                    if let Some(sp) = path.to_sk(None) {
                        let paint =
                            sk::Paint { blend_mode: sk::BlendMode::Clear, anti_alias: true, ..sk::Paint::default() };
                        let clip = self.st.clip.clone();
                        self.pm.fill_path(
                            &sp,
                            &paint,
                            sk::FillRule::Winding,
                            sk::Transform::identity(),
                            clip.as_deref(),
                        );
                    }
                }
            }
            Op::FillText { text, x, y, max_width } => self.text(text, *x, *y, *max_width, false),
            Op::StrokeText { text, x, y, max_width } => self.text(text, *x, *y, *max_width, true),
            Op::CreateLinearGradient(a) => self.grads.push(Grad { kind: GradKind::Linear(*a), stops: Vec::new() }),
            Op::CreateRadialGradient(a) => self.grads.push(Grad { kind: GradKind::Radial(*a), stops: Vec::new() }),
            Op::AddColorStop { gradient, offset, color } => {
                if let (Some(g), Some(c)) = (self.grads.get_mut(*gradient), css::color(color)) {
                    g.stops.push((*offset, c));
                }
            }
            Op::DrawImage { source, args } => self.draw_image(source, args),
            Op::PutImageData { pixels, x, y } => self.put_image_data(pixels, *x, *y),
        }
    }
}

fn run(tape: &Tape, fonts: &Fonts, notes: &mut Vec<String>, cache: &mut Sources) -> Option<sk::Pixmap> {
    let pm = sk::Pixmap::new(tape.width, tape.height)?;
    let st = State {
        ctm: ID,
        fill: Src::Color([0.0, 0.0, 0.0, 1.0]),
        stroke: Src::Color([0.0, 0.0, 0.0, 1.0]),
        line_width: 1.0,
        cap: sk::LineCap::Butt,
        join: sk::LineJoin::Miter,
        miter: 10.0,
        dash: Vec::new(),
        dash_offset: 0.0,
        font: FontSpec::default(),
        align: "start".into(),
        baseline: "alphabetic".into(),
        alpha: 1.0,
        blend: sk::BlendMode::SourceOver,
        clip: None,
        smoothing: true,
    };
    let mut r = Run { pm, st, stack: Vec::new(), path: PathB::default(), grads: Vec::new(), fonts, notes, cache };
    for op in &tape.ops {
        r.op(op);
    }
    Some(r.pm)
}

/// The tape as pixels: RGBA, 8 bits a channel, rows from the top, not premultiplied. A canvas with no area gives
/// no pixels.
pub fn rasterise(tape: &Tape, fonts: &Fonts) -> Raster {
    rasterise_cached(tape, fonts, &mut RasterCache::default())
}

/// [`rasterise`], keeping the pictures of source canvases in `cache` for the next call.
pub fn rasterise_cached(tape: &Tape, fonts: &Fonts, cache: &mut RasterCache) -> Raster {
    let mut notes = Vec::new();
    let pixels = match run(tape, fonts, &mut notes, &mut cache.sources) {
        Some(pm) => {
            let mut data = Vec::with_capacity(pm.data().len());
            for p in pm.pixels() {
                let c = p.demultiply();
                data.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
            }
            Pixels::from_rgba(tape.width, tape.height, data)
        }
        None => Pixels::from_rgba(0, 0, Vec::new()),
    };
    Raster { pixels, notes }
}
