//! The game's 2D drawings as data.
//!
//! The JS draws its instrument faces, panel lettering, markings and decals on 2D canvases
//! (`CanvasRenderingContext2D`) and uses them as textures. A browser's rasteriser cannot be reproduced bit for bit
//! (antialiasing, the system's fonts), but the **calls** can. A ported drawing function takes a [`Ctx2d`] and makes
//! the same calls with the same arguments in the same order as the JS; what it leaves is a [`Tape`], the list of
//! those calls.
//!
//! - Goldens compare tapes: `tools/golden/_support/canvas-tape.mjs` is a canvas for Node that records what the JS
//!   draws, in the form [`Tape::to_json`] writes. Numbers at the port's tolerance, everything else exactly.
//! - The program turns a tape into a texture (crate `ngc-raster`). Nothing here draws a pixel.
//!
//! **What a port must keep:** the order of calls, state changes included (`fillStyle` set twice is two entries);
//! strings exactly as the JS builds them (a font `bold 14px Arial`, a colour `rgba(255,0,0,0.5)`: format numbers
//! with `ngc_core::jsutil::js_num_str` where the JS interpolates them). The names follow the JS, in snake case:
//! `ctx.fillStyle = c` is [`Ctx2d::set_fill_style`], `ctx.arc(...)` is [`Ctx2d::arc`].
//!
//! **`measureText`** depends on the font the machine has. A [`Ctx2d`] takes the measure as a function: under test
//! it is the Node recorder's (`10 x` the UTF-16 length, [`stub_measure`]); in the program it is the rasteriser's.
//! Drawing code that lays text out by its measured width therefore gives the same tape as the JS under test, and
//! the right layout for the real font in the program.
//!
//! **Reading state back** (`ctx.lineWidth` on the right of an assignment) gives what was last set, restored by
//! `restore()` as a browser does. A browser normalises colours it hands back (`#000000` for `black`); this does
//! not, and neither does the Node recorder. No drawing in the game depends on the difference.

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// `fillStyle` / `strokeStyle`: a CSS colour as the JS wrote it, or a gradient of this tape (its index in creation
/// order, linear and radial counted together).
#[derive(Clone, Debug, PartialEq)]
pub enum Style {
    Color(String),
    Gradient(usize),
}

/// A gradient made by this context: what `createLinearGradient` / `createRadialGradient` returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gradient(pub usize);

/// RGBA pixels, 8 bits per channel, rows from the top: an `ImageData`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Arc<[u8]>,
}

impl Pixels {
    /// `createImageData(w, h)`: transparent black.
    pub fn new(width: u32, height: u32) -> Pixels {
        Pixels { width, height, data: vec![0u8; (width * height * 4) as usize].into() }
    }
    pub fn from_rgba(width: u32, height: u32, data: Vec<u8>) -> Pixels {
        assert_eq!(data.len(), (width * height * 4) as usize, "pixels: {width} x {height} RGBA");
        Pixels { width, height, data: data.into() }
    }
}

/// One call on the context, or one property set.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Save,
    Restore,
    Translate(f64, f64),
    Rotate(f64),
    Scale(f64, f64),
    /// `setTransform(a, b, c, d, e, f)`
    SetTransform([f64; 6]),
    FillStyle(Style),
    StrokeStyle(Style),
    LineWidth(f64),
    LineCap(String),
    LineJoin(String),
    MiterLimit(f64),
    SetLineDash(Vec<f64>),
    LineDashOffset(f64),
    Font(String),
    TextAlign(String),
    TextBaseline(String),
    GlobalAlpha(f64),
    GlobalCompositeOperation(String),
    ShadowBlur(f64),
    ShadowColor(String),
    ImageSmoothingEnabled(bool),
    Filter(String),
    BeginPath,
    ClosePath,
    MoveTo(f64, f64),
    LineTo(f64, f64),
    /// `arc(x, y, radius, startAngle, endAngle, counterclockwise = false)`
    Arc {
        x: f64,
        y: f64,
        r: f64,
        a0: f64,
        a1: f64,
        ccw: bool,
    },
    /// `ellipse(x, y, radiusX, radiusY, rotation, startAngle, endAngle, counterclockwise = false)`
    Ellipse {
        x: f64,
        y: f64,
        rx: f64,
        ry: f64,
        rot: f64,
        a0: f64,
        a1: f64,
        ccw: bool,
    },
    Rect(f64, f64, f64, f64),
    /// `roundRect(x, y, w, h, radius)` with one radius for the four corners (the only form the game uses)
    RoundRect(f64, f64, f64, f64, f64),
    QuadraticCurveTo(f64, f64, f64, f64),
    BezierCurveTo(f64, f64, f64, f64, f64, f64),
    Fill,
    Stroke,
    Clip,
    FillRect(f64, f64, f64, f64),
    StrokeRect(f64, f64, f64, f64),
    ClearRect(f64, f64, f64, f64),
    FillText {
        text: String,
        x: f64,
        y: f64,
        max_width: Option<f64>,
    },
    StrokeText {
        text: String,
        x: f64,
        y: f64,
        max_width: Option<f64>,
    },
    /// `createLinearGradient(x0, y0, x1, y1)`: the next gradient index
    CreateLinearGradient([f64; 4]),
    /// `createRadialGradient(x0, y0, r0, x1, y1, r1)`: the next gradient index
    CreateRadialGradient([f64; 6]),
    AddColorStop {
        gradient: usize,
        offset: f64,
        color: String,
    },
    /// `drawImage(canvas, ...)` with 2, 4 or 8 numbers; the source is another canvas as it was when drawn.
    DrawImage {
        source: Arc<Tape>,
        args: Vec<f64>,
    },
    PutImageData {
        pixels: Pixels,
        x: f64,
        y: f64,
    },
}

/// What was drawn on one canvas: its size and the calls, in order.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Tape {
    pub width: u32,
    pub height: u32,
    pub ops: Vec<Op>,
}

fn rgba_sha256(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn style_json(s: &Style) -> Value {
    match s {
        Style::Color(c) => json!(c),
        Style::Gradient(i) => json!({ "gradient": i }),
    }
}

fn text_json(name: &str, text: &str, x: f64, y: f64, max_width: Option<f64>) -> Value {
    match max_width {
        Some(w) => json!([name, text, x, y, w]),
        None => json!([name, text, x, y]),
    }
}

impl Op {
    /// The entry the Node recorder writes for the same call: `[name, ...arguments]`. A number JSON cannot carry
    /// (NaN, an infinity) is `null` on both sides.
    pub fn to_json(&self) -> Value {
        match self {
            Op::Save => json!(["save"]),
            Op::Restore => json!(["restore"]),
            Op::Translate(x, y) => json!(["translate", x, y]),
            Op::Rotate(a) => json!(["rotate", a]),
            Op::Scale(x, y) => json!(["scale", x, y]),
            Op::SetTransform(m) => json!(["setTransform", m[0], m[1], m[2], m[3], m[4], m[5]]),
            Op::FillStyle(s) => json!(["fillStyle", style_json(s)]),
            Op::StrokeStyle(s) => json!(["strokeStyle", style_json(s)]),
            Op::LineWidth(w) => json!(["lineWidth", w]),
            Op::LineCap(s) => json!(["lineCap", s]),
            Op::LineJoin(s) => json!(["lineJoin", s]),
            Op::MiterLimit(v) => json!(["miterLimit", v]),
            Op::SetLineDash(d) => json!(["setLineDash", d]),
            Op::LineDashOffset(v) => json!(["lineDashOffset", v]),
            Op::Font(s) => json!(["font", s]),
            Op::TextAlign(s) => json!(["textAlign", s]),
            Op::TextBaseline(s) => json!(["textBaseline", s]),
            Op::GlobalAlpha(v) => json!(["globalAlpha", v]),
            Op::GlobalCompositeOperation(s) => json!(["globalCompositeOperation", s]),
            Op::ShadowBlur(v) => json!(["shadowBlur", v]),
            Op::ShadowColor(s) => json!(["shadowColor", s]),
            Op::ImageSmoothingEnabled(b) => json!(["imageSmoothingEnabled", b]),
            Op::Filter(s) => json!(["filter", s]),
            Op::BeginPath => json!(["beginPath"]),
            Op::ClosePath => json!(["closePath"]),
            Op::MoveTo(x, y) => json!(["moveTo", x, y]),
            Op::LineTo(x, y) => json!(["lineTo", x, y]),
            Op::Arc { x, y, r, a0, a1, ccw } => json!(["arc", x, y, r, a0, a1, ccw]),
            Op::Ellipse { x, y, rx, ry, rot, a0, a1, ccw } => json!(["ellipse", x, y, rx, ry, rot, a0, a1, ccw]),
            Op::Rect(x, y, w, h) => json!(["rect", x, y, w, h]),
            Op::RoundRect(x, y, w, h, r) => json!(["roundRect", x, y, w, h, r]),
            Op::QuadraticCurveTo(cx, cy, x, y) => json!(["quadraticCurveTo", cx, cy, x, y]),
            Op::BezierCurveTo(c1x, c1y, c2x, c2y, x, y) => json!(["bezierCurveTo", c1x, c1y, c2x, c2y, x, y]),
            Op::Fill => json!(["fill"]),
            Op::Stroke => json!(["stroke"]),
            Op::Clip => json!(["clip"]),
            Op::FillRect(x, y, w, h) => json!(["fillRect", x, y, w, h]),
            Op::StrokeRect(x, y, w, h) => json!(["strokeRect", x, y, w, h]),
            Op::ClearRect(x, y, w, h) => json!(["clearRect", x, y, w, h]),
            Op::FillText { text, x, y, max_width } => text_json("fillText", text, *x, *y, *max_width),
            Op::StrokeText { text, x, y, max_width } => text_json("strokeText", text, *x, *y, *max_width),
            Op::CreateLinearGradient(a) => json!(["createLinearGradient", a[0], a[1], a[2], a[3]]),
            Op::CreateRadialGradient(a) => json!(["createRadialGradient", a[0], a[1], a[2], a[3], a[4], a[5]]),
            Op::AddColorStop { gradient, offset, color } => json!(["addColorStop", gradient, offset, color]),
            Op::DrawImage { source, args } => {
                let mut row = vec![
                    json!("drawImage"),
                    json!({ "width": source.width, "height": source.height, "ops": source.ops.len() }),
                ];
                row.extend(args.iter().map(|a| json!(a)));
                Value::Array(row)
            }
            Op::PutImageData { pixels, x, y } => json!([
                "putImageData",
                { "width": pixels.width, "height": pixels.height, "sha256": rgba_sha256(&pixels.data) },
                x,
                y
            ]),
        }
    }
}

impl Tape {
    /// `{ width, height, ops: [[name, ...arguments], ...] }`, the form the Node recorder writes.
    pub fn to_json(&self) -> Value {
        json!({ "width": self.width, "height": self.height, "ops": self.ops.iter().map(Op::to_json).collect::<Vec<_>>() })
    }
}

impl Tape {
    /// The tape with everything a real canvas needs to draw it again: as [`Tape::to_json`], but a `drawImage`
    /// source is the whole source tape (`{ tape: {...} }`) and `putImageData` carries its bytes
    /// (`{ width, height, data: [...] }`). tools/canvas-ab.mjs replays this form in a browser to compare the
    /// program's rasteriser with a browser's canvas. Not a golden form.
    pub fn to_replay_json(&self) -> Value {
        let ops: Vec<Value> = self
            .ops
            .iter()
            .map(|op| match op {
                Op::DrawImage { source, args } => {
                    let mut row = vec![json!("drawImage"), json!({ "tape": source.to_replay_json() })];
                    row.extend(args.iter().map(|a| json!(a)));
                    Value::Array(row)
                }
                Op::PutImageData { pixels, x, y } => json!([
                    "putImageData",
                    { "width": pixels.width, "height": pixels.height, "data": pixels.data.to_vec() },
                    x,
                    y
                ]),
                other => other.to_json(),
            })
            .collect();
        json!({ "width": self.width, "height": self.height, "ops": ops })
    }
}

/// `measureText(text).width` for a font: (the context's `font` string, the text) -> px.
pub type Measure = Arc<dyn Fn(&str, &str) -> f64 + Send + Sync>;

/// The Node recorder's `measureText`: 10 px a UTF-16 code unit, whatever the font. Goldens are recorded with it.
pub fn stub_measure(_font: &str, text: &str) -> f64 {
    text.encode_utf16().count() as f64 * 10.0
}

/// The drawing state `save()` keeps and `restore()` brings back (the part of it code can read).
#[derive(Clone, Debug)]
struct State {
    fill: Style,
    stroke: Style,
    line_width: f64,
    line_cap: String,
    line_join: String,
    line_dash: Vec<f64>,
    line_dash_offset: f64,
    font: String,
    text_align: String,
    text_baseline: String,
    global_alpha: f64,
    composite: String,
    shadow_blur: f64,
    shadow_color: String,
}

impl Default for State {
    /// A new context's values.
    fn default() -> State {
        State {
            fill: Style::Color("#000000".into()),
            stroke: Style::Color("#000000".into()),
            line_width: 1.0,
            line_cap: "butt".into(),
            line_join: "miter".into(),
            line_dash: Vec::new(),
            line_dash_offset: 0.0,
            font: "10px sans-serif".into(),
            text_align: "start".into(),
            text_baseline: "alphabetic".into(),
            global_alpha: 1.0,
            composite: "source-over".into(),
            shadow_blur: 0.0,
            shadow_color: "rgba(0, 0, 0, 0)".into(),
        }
    }
}

/// A `CanvasRenderingContext2D` that records. See the crate's notes.
pub struct Ctx2d {
    tape: Tape,
    state: State,
    stack: Vec<State>,
    gradients: usize,
    measure: Measure,
}

impl Ctx2d {
    /// A canvas of this size with the Node recorder's `measureText` (what goldens are recorded with).
    pub fn new(width: u32, height: u32) -> Ctx2d {
        Ctx2d::with_measure(width, height, Arc::new(stub_measure))
    }

    /// A canvas whose `measureText` is the caller's (the program passes its rasteriser's font metrics).
    pub fn with_measure(width: u32, height: u32, measure: Measure) -> Ctx2d {
        Ctx2d {
            tape: Tape { width, height, ops: Vec::new() },
            state: State::default(),
            stack: Vec::new(),
            gradients: 0,
            measure,
        }
    }

    /// `canvas.width`
    pub fn width(&self) -> u32 {
        self.tape.width
    }
    /// `canvas.height`
    pub fn height(&self) -> u32 {
        self.tape.height
    }
    /// `canvas.width = w; canvas.height = h`: the canvas starts again, cleared, with a new context's state.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.tape = Tape { width, height, ops: Vec::new() };
        self.state = State::default();
        self.stack.clear();
        self.gradients = 0;
    }
    /// What has been drawn so far.
    pub fn tape(&self) -> &Tape {
        &self.tape
    }
    /// The finished drawing.
    pub fn into_tape(self) -> Tape {
        self.tape
    }
    /// The drawing so far as a source for another canvas's `drawImage` (the canvas as it is now).
    pub fn snapshot(&self) -> Arc<Tape> {
        Arc::new(self.tape.clone())
    }
    fn push(&mut self, op: Op) {
        self.tape.ops.push(op);
    }

    // ---- state
    pub fn save(&mut self) {
        self.stack.push(self.state.clone());
        self.push(Op::Save);
    }
    /// As a browser: with nothing saved it does nothing to the state (the call is still on the tape).
    pub fn restore(&mut self) {
        if let Some(s) = self.stack.pop() {
            self.state = s;
        }
        self.push(Op::Restore);
    }
    pub fn translate(&mut self, x: f64, y: f64) {
        self.push(Op::Translate(x, y));
    }
    pub fn rotate(&mut self, angle: f64) {
        self.push(Op::Rotate(angle));
    }
    pub fn scale(&mut self, x: f64, y: f64) {
        self.push(Op::Scale(x, y));
    }
    #[allow(clippy::many_single_char_names)]
    pub fn set_transform(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        self.push(Op::SetTransform([a, b, c, d, e, f]));
    }

    // ---- properties (setters record; getters give what was last set)
    pub fn set_fill_style(&mut self, color: &str) {
        self.state.fill = Style::Color(color.to_string());
        self.push(Op::FillStyle(Style::Color(color.to_string())));
    }
    pub fn set_fill_gradient(&mut self, g: Gradient) {
        self.state.fill = Style::Gradient(g.0);
        self.push(Op::FillStyle(Style::Gradient(g.0)));
    }
    pub fn fill_style(&self) -> &Style {
        &self.state.fill
    }
    pub fn set_stroke_style(&mut self, color: &str) {
        self.state.stroke = Style::Color(color.to_string());
        self.push(Op::StrokeStyle(Style::Color(color.to_string())));
    }
    pub fn set_stroke_gradient(&mut self, g: Gradient) {
        self.state.stroke = Style::Gradient(g.0);
        self.push(Op::StrokeStyle(Style::Gradient(g.0)));
    }
    pub fn stroke_style(&self) -> &Style {
        &self.state.stroke
    }
    pub fn set_line_width(&mut self, w: f64) {
        self.state.line_width = w;
        self.push(Op::LineWidth(w));
    }
    pub fn line_width(&self) -> f64 {
        self.state.line_width
    }
    pub fn set_line_cap(&mut self, cap: &str) {
        self.state.line_cap = cap.to_string();
        self.push(Op::LineCap(cap.to_string()));
    }
    pub fn line_cap(&self) -> &str {
        &self.state.line_cap
    }
    pub fn set_line_join(&mut self, join: &str) {
        self.state.line_join = join.to_string();
        self.push(Op::LineJoin(join.to_string()));
    }
    pub fn line_join(&self) -> &str {
        &self.state.line_join
    }
    pub fn set_miter_limit(&mut self, v: f64) {
        self.push(Op::MiterLimit(v));
    }
    pub fn set_line_dash(&mut self, segments: &[f64]) {
        self.state.line_dash = segments.to_vec();
        self.push(Op::SetLineDash(segments.to_vec()));
    }
    /// `getLineDash()`
    pub fn line_dash(&self) -> &[f64] {
        &self.state.line_dash
    }
    pub fn set_line_dash_offset(&mut self, v: f64) {
        self.state.line_dash_offset = v;
        self.push(Op::LineDashOffset(v));
    }
    pub fn line_dash_offset(&self) -> f64 {
        self.state.line_dash_offset
    }
    pub fn set_font(&mut self, font: &str) {
        self.state.font = font.to_string();
        self.push(Op::Font(font.to_string()));
    }
    pub fn font(&self) -> &str {
        &self.state.font
    }
    pub fn set_text_align(&mut self, align: &str) {
        self.state.text_align = align.to_string();
        self.push(Op::TextAlign(align.to_string()));
    }
    pub fn text_align(&self) -> &str {
        &self.state.text_align
    }
    pub fn set_text_baseline(&mut self, baseline: &str) {
        self.state.text_baseline = baseline.to_string();
        self.push(Op::TextBaseline(baseline.to_string()));
    }
    pub fn text_baseline(&self) -> &str {
        &self.state.text_baseline
    }
    pub fn set_global_alpha(&mut self, a: f64) {
        self.state.global_alpha = a;
        self.push(Op::GlobalAlpha(a));
    }
    pub fn global_alpha(&self) -> f64 {
        self.state.global_alpha
    }
    pub fn set_global_composite_operation(&mut self, op: &str) {
        self.state.composite = op.to_string();
        self.push(Op::GlobalCompositeOperation(op.to_string()));
    }
    pub fn global_composite_operation(&self) -> &str {
        &self.state.composite
    }
    pub fn set_shadow_blur(&mut self, v: f64) {
        self.state.shadow_blur = v;
        self.push(Op::ShadowBlur(v));
    }
    pub fn shadow_blur(&self) -> f64 {
        self.state.shadow_blur
    }
    pub fn set_shadow_color(&mut self, color: &str) {
        self.state.shadow_color = color.to_string();
        self.push(Op::ShadowColor(color.to_string()));
    }
    pub fn shadow_color(&self) -> &str {
        &self.state.shadow_color
    }
    pub fn set_image_smoothing_enabled(&mut self, on: bool) {
        self.push(Op::ImageSmoothingEnabled(on));
    }
    pub fn set_filter(&mut self, filter: &str) {
        self.push(Op::Filter(filter.to_string()));
    }

    // ---- paths
    pub fn begin_path(&mut self) {
        self.push(Op::BeginPath);
    }
    pub fn close_path(&mut self) {
        self.push(Op::ClosePath);
    }
    pub fn move_to(&mut self, x: f64, y: f64) {
        self.push(Op::MoveTo(x, y));
    }
    pub fn line_to(&mut self, x: f64, y: f64) {
        self.push(Op::LineTo(x, y));
    }
    /// `arc(x, y, radius, startAngle, endAngle)`: clockwise.
    pub fn arc(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64) {
        self.push(Op::Arc { x, y, r, a0, a1, ccw: false });
    }
    /// `arc(x, y, radius, startAngle, endAngle, counterclockwise)`
    pub fn arc_ccw(&mut self, x: f64, y: f64, r: f64, a0: f64, a1: f64, ccw: bool) {
        self.push(Op::Arc { x, y, r, a0, a1, ccw });
    }
    /// `ellipse(x, y, radiusX, radiusY, rotation, startAngle, endAngle)`: clockwise.
    #[allow(clippy::too_many_arguments)]
    pub fn ellipse(&mut self, x: f64, y: f64, rx: f64, ry: f64, rot: f64, a0: f64, a1: f64) {
        self.push(Op::Ellipse { x, y, rx, ry, rot, a0, a1, ccw: false });
    }
    #[allow(clippy::too_many_arguments)]
    pub fn ellipse_ccw(&mut self, x: f64, y: f64, rx: f64, ry: f64, rot: f64, a0: f64, a1: f64, ccw: bool) {
        self.push(Op::Ellipse { x, y, rx, ry, rot, a0, a1, ccw });
    }
    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.push(Op::Rect(x, y, w, h));
    }
    pub fn round_rect(&mut self, x: f64, y: f64, w: f64, h: f64, radius: f64) {
        self.push(Op::RoundRect(x, y, w, h, radius));
    }
    pub fn quadratic_curve_to(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        self.push(Op::QuadraticCurveTo(cx, cy, x, y));
    }
    pub fn bezier_curve_to(&mut self, c1x: f64, c1y: f64, c2x: f64, c2y: f64, x: f64, y: f64) {
        self.push(Op::BezierCurveTo(c1x, c1y, c2x, c2y, x, y));
    }
    pub fn fill(&mut self) {
        self.push(Op::Fill);
    }
    pub fn stroke(&mut self) {
        self.push(Op::Stroke);
    }
    pub fn clip(&mut self) {
        self.push(Op::Clip);
    }

    // ---- rectangles and text
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.push(Op::FillRect(x, y, w, h));
    }
    pub fn stroke_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.push(Op::StrokeRect(x, y, w, h));
    }
    pub fn clear_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.push(Op::ClearRect(x, y, w, h));
    }
    pub fn fill_text(&mut self, text: &str, x: f64, y: f64) {
        self.push(Op::FillText { text: text.to_string(), x, y, max_width: None });
    }
    pub fn fill_text_max(&mut self, text: &str, x: f64, y: f64, max_width: f64) {
        self.push(Op::FillText { text: text.to_string(), x, y, max_width: Some(max_width) });
    }
    pub fn stroke_text(&mut self, text: &str, x: f64, y: f64) {
        self.push(Op::StrokeText { text: text.to_string(), x, y, max_width: None });
    }
    /// `measureText(text).width` in the current font. Not on the tape: it draws nothing.
    pub fn measure_text(&self, text: &str) -> f64 {
        (self.measure)(&self.state.font, text)
    }

    // ---- gradients
    pub fn create_linear_gradient(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> Gradient {
        self.push(Op::CreateLinearGradient([x0, y0, x1, y1]));
        self.gradients += 1;
        Gradient(self.gradients - 1)
    }
    pub fn create_radial_gradient(&mut self, x0: f64, y0: f64, r0: f64, x1: f64, y1: f64, r1: f64) -> Gradient {
        self.push(Op::CreateRadialGradient([x0, y0, r0, x1, y1, r1]));
        self.gradients += 1;
        Gradient(self.gradients - 1)
    }
    /// `gradient.addColorStop(offset, color)`
    pub fn add_color_stop(&mut self, g: Gradient, offset: f64, color: &str) {
        self.push(Op::AddColorStop { gradient: g.0, offset, color: color.to_string() });
    }

    // ---- images
    /// `drawImage(canvas, dx, dy)`
    pub fn draw_image(&mut self, source: &Arc<Tape>, dx: f64, dy: f64) {
        self.push(Op::DrawImage { source: source.clone(), args: vec![dx, dy] });
    }
    /// `drawImage(canvas, dx, dy, dw, dh)`
    pub fn draw_image_scaled(&mut self, source: &Arc<Tape>, dx: f64, dy: f64, dw: f64, dh: f64) {
        self.push(Op::DrawImage { source: source.clone(), args: vec![dx, dy, dw, dh] });
    }
    /// `drawImage(canvas, sx, sy, sw, sh, dx, dy, dw, dh)`
    #[allow(clippy::too_many_arguments)]
    pub fn draw_image_sub(
        &mut self,
        source: &Arc<Tape>,
        sx: f64,
        sy: f64,
        sw: f64,
        sh: f64,
        dx: f64,
        dy: f64,
        dw: f64,
        dh: f64,
    ) {
        self.push(Op::DrawImage { source: source.clone(), args: vec![sx, sy, sw, sh, dx, dy, dw, dh] });
    }
    /// `putImageData(imageData, x, y)`
    pub fn put_image_data(&mut self, pixels: &Pixels, x: f64, y: f64) {
        self.push(Op::PutImageData { pixels: pixels.clone(), x, y });
    }
}
