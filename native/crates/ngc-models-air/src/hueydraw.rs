//! `game/js/hueycockpit.js`'s drawings: every canvas of the UH-1H cockpit as the JS draws it, call for call, on a
//! [`Ctx2d`] (crate `ngc-canvas`; the worked example is `crate::gaugekit`). Golden:
//! tools/golden/models/canvas-hueycockpit.mjs, test tests/canvas_hueycockpit.rs.
//!
//! - The dial kit: hueycockpit.js keeps its own copies of the gauge helpers. `txt` (always the sans font), `faceBg`,
//!   `band`, `radial`, `needle`, `hub` and `offFlag` make the same calls as gaugekit.js's and are called from there;
//!   `dialFace` differs (it sets the tick colour first, minor ticks from 0.8 R to 0.92 R, a unit line): [`dial_face`].
//! - The faces: a gauge with a static part (`gauge(key, size, face, dyn)` with a `face`) has it pre-rendered into a
//!   canvas of its own (`<gauge>.face`, [`HueyCockpit::gauge_face`]); every redraw clears the gauge's canvas, draws the
//!   face with `drawImage` and the moving parts over it. The attitude indicator and the RMI draw everything live.
//! - The contract (native-briefs/canvas.md): [`HueyCockpit::canvas_names`] and [`HueyCockpit::draw_canvas`]. A
//!   canvas the JS redraws is drawn as its last redraw left it: the update keeps what each redraw was given (the
//!   gauges' [`Dial`], the compass heading, the lit captions, the scope's picture, the M130 counters, the radios'
//!   power), so after an update the program draws exactly the names in [`HueyCockpit::redraws`].

use crate::gaugekit::{self as k, D2R, SANS, TAU, p2};
use crate::hueycockpit::{CAPTIONS, Dial, Dispenser, GaugeKind, HueyCockpit, ralt_map, tach_map, vsi_map};
use crate::rwrscope::{RwrThreat, draw_rwr};
use crate::uh1panels::{OVERHEAD_ITEMS, OVERHEAD_PANELS, PANEL_ITEMS, PEDESTAL_COLUMNS};
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use std::f64::consts::PI;
use std::sync::Arc;

/// What the scope was drawn with at its last redraw (`drawRwr(rwrT.ctx, 192, R, S.hdg, performance.now() / 1000,
/// 'apr39', pw)`).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct RwrDraw {
    pub threats: Vec<RwrThreat>,
    pub yaw: f64,
    pub t: f64,
    pub power: bool,
}

/// `txt(c, t, x, y, col, size, align = 'center', bold = true)`: the sans font always.
fn txt(c: &mut Ctx2d, t: &str, x: f64, y: f64, col: &str, size: f64) {
    k::txt_full(c, t, x, y, col, size, "center", SANS, true);
}

/// `v || d` for an option a face may leave out (0 counts as absent, as `||` reads it).
fn or(v: Option<f64>, d: f64) -> f64 {
    match v {
        Some(x) if x != 0.0 && !x.is_nan() => x,
        _ => d,
    }
}

/// `dialFace(c, W, o)`'s `o`.
struct Face<'a> {
    map: &'a dyn Fn(f64) -> f64,
    v0: f64,
    v1: f64,
    major: f64,
    minor: f64,
    labels: Vec<(f64, String)>,
    bands: Vec<(f64, f64, &'a str)>,
    reds: Vec<f64>,
    lr: Option<f64>,
    ls: Option<f64>,
    title: &'a str,
    ty: Option<f64>,
    ts: Option<f64>,
    unit: &'a str,
    uy: Option<f64>,
}

impl<'a> Face<'a> {
    fn new(map: &'a dyn Fn(f64) -> f64, v0: f64, v1: f64, major: f64, minor: f64) -> Face<'a> {
        Face {
            map,
            v0,
            v1,
            major,
            minor,
            labels: Vec::new(),
            bands: Vec::new(),
            reds: Vec::new(),
            lr: None,
            ls: None,
            title: "",
            ty: None,
            ts: None,
            unit: "",
            uy: None,
        }
    }
}

/// `values.map(v => [v, String(f(v))])`
fn labels(vs: &[f64], f: impl Fn(f64) -> f64) -> Vec<(f64, String)> {
    vs.iter().map(|&v| (v, js_num_str(f(v)))).collect()
}

/// `dialFace(c, W, o)`: a standard round gauge face: coloured arcs, ticks, red radials, labels, title, unit.
fn dial_face(c: &mut Ctx2d, w: f64, o: &Face) {
    let r = w / 2.0;
    let mp = o.map;
    k::face_bg(c, w, "#0c0d0e");
    for &(va, vb, col) in &o.bands {
        k::band(c, r, mp(va), mp(vb), col, r * 0.86, r * 0.09);
    }
    c.set_stroke_style("#ecebe2");
    let mut v = o.v0;
    while v <= o.v1 + 1e-6 {
        let maj = (v / o.major - m::round(v / o.major)).abs() < 1e-4;
        k::radial(
            c,
            r,
            mp(v),
            "#ecebe2",
            r * (if maj { 0.74 } else { 0.8 }),
            r * 0.92,
            if maj { r * 0.045 } else { r * 0.025 },
        );
        v += o.minor;
    }
    for &v in &o.reds {
        k::radial(c, r, mp(v), "#e8281a", r * 0.7, r * 0.96, r * 0.06);
    }
    for (v, t) in &o.labels {
        let [x, y] = p2(r, r * or(o.lr, 0.56), mp(*v));
        txt(c, t, x, y, "#ecebe2", r * or(o.ls, 0.2));
    }
    if !o.title.is_empty() {
        let lines: Vec<&str> = o.title.split('|').collect();
        let n = lines.len() as f64;
        for (i, t) in lines.iter().enumerate() {
            txt(c, t, r, r * or(o.ty, 1.36) + (i as f64 - (n - 1.0) / 2.0) * r * 0.15, "#cfcdc0", r * or(o.ts, 0.12));
        }
    }
    if !o.unit.is_empty() {
        txt(c, o.unit, r, r * or(o.uy, 0.62), "#cfcdc0", r * 0.11);
    }
}

/// `F.small(o)`: title in the upper half, end labels only: `SM(title, v0, v1, major, minor, labels, bands, reds,
/// unit)`.
#[allow(clippy::too_many_arguments)]
fn small(
    c: &mut Ctx2d,
    w: f64,
    title: &str,
    v0: f64,
    v1: f64,
    major: f64,
    minor: f64,
    lab: &[f64],
    bands: &[(f64, f64, &str)],
    reds: &[f64],
    unit: &str,
) {
    let map = |v: f64| k::lin(v0, -135.0, v1, 135.0, v);
    let mut o = Face::new(&map, v0, v1, major, minor);
    o.labels = labels(&[lab[0], lab[lab.len() - 1]], |v| v);
    o.bands = bands.to_vec();
    o.reds = reds.to_vec();
    o.title = title;
    o.unit = unit;
    (o.ls, o.lr, o.ts, o.ty, o.uy) = (Some(0.24), Some(0.6), Some(0.15), Some(0.6), Some(1.36));
    dial_face(c, w, &o);
}

/// `asiMap(v)`
fn asi_map(v: f64) -> f64 {
    crate::hueycockpit::asi_map(v)
}

const GRN: &str = "#2db040";

/// The four cardinal letters, else the bearing in tens.
fn card(a: i64) -> String {
    match a {
        0 => "N".into(),
        90 => "E".into(),
        180 => "S".into(),
        270 => "W".into(),
        _ => js_num_str(a as f64 / 10.0),
    }
}

/// The static face of a gauge (`F.<key>` / `SM(...)`), by the gauge's key without the copilot's `2`.
fn draw_face(c: &mut Ctx2d, key: &str, w: f64) {
    let r = w / 2.0;
    match key {
        "asi" => {
            let mut o = Face::new(&asi_map, 20.0, 150.0, 10.0, 5.0);
            o.labels = labels(&[20.0, 40.0, 60.0, 80.0, 100.0, 120.0, 140.0], |v| v);
            o.reds = vec![124.0];
            (o.title, o.ty, o.unit, o.uy) = ("AIRSPEED", Some(1.32), "KNOTS", Some(0.66));
            dial_face(c, w, &o);
        }
        "alt" => {
            let map = |v: f64| k::lin(0.0, 0.0, 1000.0, 360.0, v);
            let mut o = Face::new(&map, 0.0, 980.0, 100.0, 20.0);
            o.labels = (0..10).map(|i| (i as f64 * 100.0, js_num_str(i as f64))).collect();
            (o.ls, o.lr, o.title, o.ty, o.unit, o.uy) =
                (Some(0.24), Some(0.6), "ALT", Some(1.38), "100 FEET", Some(0.76));
            dial_face(c, w, &o);
            c.set_fill_style("#000");
            c.fill_rect(r * 1.2, r * 0.86, r * 0.58, r * 0.28);
            c.set_stroke_style("#555");
            c.stroke_rect(r * 1.2, r * 0.86, r * 0.58, r * 0.28);
            txt(c, "29.92", r * 1.49, r * 1.0, "#ecebe2", r * 0.16);
        }
        "vsi" => {
            k::face_bg(c, w, "#0c0d0e");
            for v in [-4000, -3000, -2000, -1500, -1000, -500, 0, 500, 1000, 1500, 2000, 3000, 4000] {
                k::radial(c, r, vsi_map(v as f64), "#ecebe2", r * 0.74, r * 0.92, r * 0.045);
            }
            let mut v = -1000i64;
            while v <= 1000 {
                if v % 500 != 0 {
                    k::radial(c, r, vsi_map(v as f64), "#ecebe2", r * 0.82, r * 0.92, r * 0.025);
                }
                v += 100;
            }
            for v in [0, 1000, 2000, 4000, -1000, -2000, -4000] {
                let [x, y] = p2(r, r * 0.56, vsi_map(v as f64));
                txt(c, &js_num_str((v as f64 / 1000.0).abs()), x, y, "#ecebe2", r * 0.2);
            }
            txt(c, "UP", r * 0.66, r * 0.68, "#cfcdc0", r * 0.12);
            txt(c, "DOWN", r * 0.66, r * 1.32, "#cfcdc0", r * 0.12);
            txt(c, "VERT SPEED", r * 1.1, r * 0.7, "#cfcdc0", r * 0.1);
            txt(c, "1000 FT/MIN", r * 1.1, r * 1.3, "#cfcdc0", r * 0.09);
        }
        "ts" => {
            k::face_bg(c, w, "#0c0d0e");
            for a in [-18.0, 18.0] {
                c.set_stroke_style("#ecebe2");
                c.set_line_width(r * 0.05);
                let [x, y] = p2(r, r * 0.8, a);
                c.stroke_rect(x - r * 0.07, y - r * 0.1, r * 0.14, r * 0.2);
            }
            k::radial(c, r, 0.0, "#ecebe2", r * 0.72, r * 0.92, r * 0.05);
            txt(c, "L", r * 0.42, r * 0.6, "#ecebe2", r * 0.2);
            txt(c, "R", r * 1.58, r * 0.6, "#ecebe2", r * 0.2);
            k::band(c, r, 152.0, 208.0, "#c8c4b0", r * 0.62, r * 0.2);
            txt(c, "2 MIN TURN", r, r * 1.0, "#cfcdc0", r * 0.11);
        }
        "tq" => {
            let map = |v: f64| k::lin(0.0, -150.0, 60.0, 150.0, v);
            let mut o = Face::new(&map, 0.0, 60.0, 10.0, 2.0);
            o.labels = labels(&[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0], |v| v);
            o.bands = vec![(0.0, 50.0, GRN)];
            o.reds = vec![50.0];
            (o.title, o.unit) = ("TORQUE", "PSI");
            dial_face(c, w, &o);
        }
        "n1" => {
            let map = |v: f64| k::lin(0.0, -150.0, 100.0, 150.0, v);
            let mut o = Face::new(&map, 0.0, 100.0, 10.0, 2.0);
            o.labels = labels(&[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], |v| v);
            o.reds = vec![101.5];
            (o.title, o.ts, o.ty, o.unit, o.uy) = ("GAS PROD", Some(0.12), Some(0.64), "% RPM", Some(0.78));
            dial_face(c, w, &o);
            // units sub-dial
            c.set_fill_style("#000");
            c.begin_path();
            c.arc(r, r * 1.3, r * 0.17, 0.0, TAU);
            c.fill();
            for i in 0..10 {
                let a = i as f64 * 36.0 * D2R;
                c.set_stroke_style("#ccc");
                c.set_line_width(2.0);
                c.begin_path();
                c.move_to(r + m::sin(a) * r * 0.12, r * 1.3 - m::cos(a) * r * 0.12);
                c.line_to(r + m::sin(a) * r * 0.16, r * 1.3 - m::cos(a) * r * 0.16);
                c.stroke();
            }
        }
        "egt" => {
            let map = |v: f64| k::lin(0.0, -135.0, 1000.0, 135.0, v);
            let mut o = Face::new(&map, 0.0, 1000.0, 100.0, 50.0);
            o.labels = labels(&[0.0, 200.0, 400.0, 600.0, 800.0, 1000.0], |v| v / 100.0);
            o.bands = vec![(400.0, 610.0, GRN), (610.0, 760.0, "#e8c020")];
            o.reds = vec![760.0];
            (o.title, o.unit) = ("EXH TEMP", "°C x100");
            dial_face(c, w, &o);
        }
        "tach" => {
            k::face_bg(c, w, "#0c0d0e");
            k::band(c, r, tach_map(6400.0), tach_map(6600.0), GRN, r * 0.88, r * 0.08);
            k::radial(c, r, tach_map(6700.0), "#e8281a", r * 0.8, r * 0.96, r * 0.05);
            let mut e = 0i64;
            while e <= 7000 {
                let minor = e % 1000 != 0;
                k::radial(
                    c,
                    r,
                    tach_map(e as f64),
                    "#ecebe2",
                    r * (if minor { 0.86 } else { 0.78 }),
                    r * 0.93,
                    if minor { r * 0.025 } else { r * 0.04 },
                );
                e += 500;
            }
            let mut e = 0i64;
            while e <= 7000 {
                let [x, y] = p2(r, r * 0.66, tach_map(e as f64));
                txt(c, &js_num_str(e as f64 / 100.0), x, y, "#ecebe2", r * 0.14);
                e += 1000;
            }
            // rotor scale on the inner ring, aligned so 324 rpm sits on 6600 (married needles)
            let rm = |rr: f64| tach_map(rr * 6600.0 / 324.0);
            k::band(c, r, rm(294.0), rm(324.0), GRN, r * 0.46, r * 0.07);
            for rr in [294.0, 339.0] {
                k::radial(c, r, rm(rr), "#e8281a", r * 0.4, r * 0.53, r * 0.045);
            }
            let mut rr = 0i64;
            while rr <= 350 {
                k::radial(c, r, rm(rr as f64), "#ecebe2", r * 0.42, r * 0.5, r * 0.025);
                rr += 50;
            }
            for rr in [0.0, 100.0, 200.0, 300.0] {
                let [x, y] = p2(r, r * 0.3, rm(rr));
                txt(c, &js_num_str(rr / 10.0), x, y, "#cfcdc0", r * 0.1);
            }
            txt(c, "ENGINE", r * 0.7, r * 1.4, "#cfcdc0", r * 0.09);
            txt(c, "ROTOR", r * 1.3, r * 1.4, "#cfcdc0", r * 0.09);
            txt(c, "RPM", r, r * 1.55, "#cfcdc0", r * 0.1);
        }
        "fuel" => {
            let map = |v: f64| k::lin(0.0, -135.0, 1600.0, 135.0, v);
            let mut o = Face::new(&map, 0.0, 1600.0, 200.0, 100.0);
            o.labels = labels(&[0.0, 400.0, 800.0, 1200.0, 1600.0], |v| v / 100.0);
            (o.ls, o.title, o.ts, o.ty, o.unit) = (Some(0.22), "FUEL", Some(0.14), Some(1.4), "LBS x100");
            dial_face(c, w, &o);
        }
        "ralt" => {
            let mut o = Face::new(&ralt_map, 0.0, 200.0, 50.0, 10.0);
            o.labels = labels(&[0.0, 50.0, 100.0, 150.0, 200.0], |v| v);
            (o.ls, o.title, o.ts, o.ty) = (Some(0.15), "RADAR ALT", Some(0.11), Some(0.68));
            dial_face(c, w, &o);
            for f in [500.0, 1000.0, 1500.0] {
                k::radial(c, r, ralt_map(f), "#ecebe2", r * 0.74, r * 0.92, r * 0.045);
                let [x, y] = p2(r, r * 0.56, ralt_map(f));
                txt(c, &js_num_str(f / 100.0), x, y, "#ecebe2", r * 0.15);
            }
        }
        "clk" => {
            let map = |v: f64| k::lin(0.0, 0.0, 60.0, 360.0, v);
            let mut o = Face::new(&map, 0.0, 59.0, 5.0, 1.0);
            o.labels = [12.0, 3.0, 6.0, 9.0].iter().map(|&h| (h * 5.0 % 60.0, js_num_str(h))).collect();
            (o.ls, o.lr) = (Some(0.26), Some(0.58));
            dial_face(c, w, &o);
        }
        "cdi" => {
            k::face_bg(c, w, "#0c0d0e");
            let mut a = 0i64;
            while a < 360 {
                let minor = a % 30 != 0;
                k::radial(c, r, a as f64, "#ecebe2", r * (if minor { 0.84 } else { 0.76 }), r * 0.94, r * 0.03);
                a += 10;
            }
            let mut a = 0i64;
            while a < 360 {
                let [x, y] = p2(r, r * 0.62, a as f64);
                txt(c, &card(a), x, y, "#ecebe2", r * 0.15);
                a += 30;
            }
            for i in -2..=2 {
                if i != 0 {
                    c.set_fill_style("#ecebe2");
                    c.begin_path();
                    c.arc(r + i as f64 * r * 0.17, r, r * 0.035, 0.0, TAU);
                    c.fill();
                }
            }
            c.set_fill_style("#ecebe2");
            c.begin_path();
            c.move_to(r, r * 0.08);
            c.line_to(r - r * 0.06, r * 0.2);
            c.line_to(r + r * 0.06, r * 0.2);
            c.fill();
        }
        "xop" => small(
            c,
            w,
            "XMSN OIL|PRESS",
            0.0,
            100.0,
            20.0,
            10.0,
            &[0.0, 50.0, 100.0],
            &[(40.0, 70.0, GRN)],
            &[30.0, 70.0],
            "PSI",
        ),
        "xot" => small(
            c,
            w,
            "XMSN OIL|TEMP",
            -70.0,
            150.0,
            50.0,
            10.0,
            &[-50.0, 50.0, 150.0],
            &[(15.0, 110.0, GRN)],
            &[110.0],
            "°C",
        ),
        "eop" => small(
            c,
            w,
            "ENG OIL|PRESS",
            0.0,
            100.0,
            20.0,
            10.0,
            &[0.0, 50.0, 100.0],
            &[(80.0, 100.0, GRN)],
            &[25.0, 100.0],
            "PSI",
        ),
        "eot" => small(
            c,
            w,
            "ENG OIL|TEMP",
            -70.0,
            150.0,
            50.0,
            10.0,
            &[-50.0, 50.0, 150.0],
            &[(0.0, 93.0, GRN)],
            &[93.0],
            "°C",
        ),
        "fp" => small(
            c,
            w,
            "FUEL|PRESS",
            0.0,
            50.0,
            10.0,
            5.0,
            &[0.0, 25.0, 50.0],
            &[(5.0, 35.0, GRN)],
            &[5.0, 35.0],
            "PSI",
        ),
        "dcv" => small(c, w, "DC|VOLTS", 0.0, 30.0, 5.0, 1.0, &[0.0, 10.0, 20.0, 30.0], &[(26.0, 29.0, GRN)], &[], ""),
        "load" => small(c, w, "MAIN GEN|LOAD", 0.0, 1.0, 0.25, 0.05, &[0.0, 0.5, 1.0], &[], &[1.0], ""),
        "sload" => small(c, w, "STBY GEN|LOAD", 0.0, 1.0, 0.25, 0.05, &[0.0, 0.5, 1.0], &[], &[1.0], ""),
        "acv" => {
            small(c, w, "AC|VOLTS", 0.0, 150.0, 50.0, 10.0, &[0.0, 50.0, 100.0, 150.0], &[(112.0, 118.0, GRN)], &[], "")
        }
        other => unreachable!("no face for gauge {other}"),
    }
}

/// `offFlag(c, W, text, x, y, rot)` for each flag the dial shows.
fn flags(c: &mut Ctx2d, w: f64, d: &Dial) {
    for f in &d.flags {
        k::off_flag(c, w, f.text, f.x, f.y, f.rot);
    }
}

/// `hub(c, R, r)`
fn hub(c: &mut Ctx2d, r: f64, rr: f64) {
    k::hub(c, r, rr);
}

/// `needle(c, R, a, len, col, w, tail = 0.2)` about the centre.
fn needle(c: &mut Ctx2d, r: f64, a: f64, len: f64, col: &str, w: f64, tail: f64) {
    k::needle_full(c, r, a, len, col, w, tail, r, r);
}

/// A gauge's live part (its `dyn`), from what the update said it shows.
fn draw_dyn(c: &mut Ctx2d, kind: GaugeKind, w: f64, d: &Dial) {
    let r = w / 2.0;
    let off = |c: &mut Ctx2d| k::off_flag(c, w, "OFF", 0.3, 0.62, -0.35);
    match kind {
        GaugeKind::Asi | GaugeKind::Vsi => {
            if d.failed {
                return off(c);
            }
            k::needle(c, r, d.needles[0], r * 0.86);
            hub(c, r, 0.09);
        }
        GaugeKind::Simple { .. } => {
            if d.failed {
                return off(c);
            }
            needle(c, r, d.needles[0], r * 0.86, "#f2f2ea", r * 0.09, 0.2);
            hub(c, r, 0.1);
            flags(c, w, d);
        }
        GaugeKind::Adi => {
            c.clear_rect(0.0, 0.0, w, w);
            let ppd = r * 0.024;
            c.save();
            c.begin_path();
            c.arc(r, r, r * 0.97, 0.0, TAU);
            c.clip();
            c.translate(r, r);
            c.rotate(d.card.expect("the ball's roll"));
            let off = d.pitch_deg * ppd;
            c.set_fill_style("#4a86c4");
            c.fill_rect(-w, -2.0 * w + off, 2.0 * w, 2.0 * w);
            c.set_fill_style("#5a3a1e");
            c.fill_rect(-w, off, 2.0 * w, 2.0 * w);
            c.set_stroke_style("#fff");
            c.set_line_width(r * 0.03);
            c.begin_path();
            c.move_to(-w, off);
            c.line_to(w, off);
            c.stroke();
            c.set_line_width(r * 0.018);
            let mut p = -30i64;
            while p <= 30 {
                if p != 0 {
                    let y = off - p as f64 * ppd;
                    let ww = if p % 10 != 0 { r * 0.12 } else { r * 0.26 };
                    c.set_stroke_style(if p > 0 { "#fff" } else { "#f0f0f0" });
                    c.begin_path();
                    c.move_to(-ww, y);
                    c.line_to(ww, y);
                    c.stroke();
                    if p % 10 == 0 {
                        let s = js_num_str((p as f64).abs());
                        txt(c, &s, -ww - r * 0.12, y, "#fff", r * 0.11);
                        txt(c, &s, ww + r * 0.12, y, "#fff", r * 0.11);
                    }
                }
                p += 5;
            }
            // bank pointer rides the ball
            c.set_fill_style("#fff");
            c.begin_path();
            c.move_to(0.0, -r * 0.78);
            c.line_to(-r * 0.06, -r * 0.66);
            c.line_to(r * 0.06, -r * 0.66);
            c.fill();
            c.restore();
            // fixed bank scale and the miniature aircraft
            c.set_fill_style("#111");
            c.begin_path();
            c.arc(r, r, r, 0.0, TAU);
            c.arc_ccw(r, r, r * 0.8, 0.0, TAU, true);
            c.fill();
            for a in [-60.0, -30.0, -20.0, -10.0, 10.0, 20.0, 30.0, 60.0] {
                let a: f64 = a;
                k::radial(c, r, a, "#ecebe2", r * 0.8, r * (if a.abs() % 30.0 != 0.0 { 0.9 } else { 0.97 }), r * 0.03);
            }
            c.set_fill_style("#ecebe2");
            c.begin_path();
            c.move_to(r, r * 0.2);
            c.line_to(r - r * 0.07, r * 0.06);
            c.line_to(r + r * 0.07, r * 0.06);
            c.fill();
            c.set_stroke_style("#ff9a20");
            c.set_line_width(r * 0.07);
            c.set_line_cap("round");
            c.begin_path();
            c.move_to(r - r * 0.55, r);
            c.line_to(r - r * 0.2, r);
            c.line_to(r - r * 0.1, r + r * 0.1);
            c.move_to(r + r * 0.55, r);
            c.line_to(r + r * 0.2, r);
            c.line_to(r + r * 0.1, r + r * 0.1);
            c.stroke();
            c.set_fill_style("#ff9a20");
            c.begin_path();
            c.arc(r, r, r * 0.045, 0.0, TAU);
            c.fill();
            c.set_line_cap("butt");
            flags(c, w, d);
        }
        GaugeKind::Rmi => {
            // compass card turning with the heading; no station tuned: both needles parked at 3 o'clock
            k::face_bg(c, w, "#0c0d0e");
            if d.failed {
                return off(c);
            }
            c.save();
            c.translate(r, r);
            c.rotate(d.card.expect("the card's heading"));
            let mut a = 0i64;
            while a < 360 {
                let l = if a % 30 != 0 { if a % 10 != 0 { 0.07 } else { 0.11 } } else { 0.15 };
                let af = a as f64;
                c.set_stroke_style("#ecebe2");
                c.set_line_width(r * 0.025);
                c.begin_path();
                c.move_to(m::sin(af * D2R) * r * 0.88, -m::cos(af * D2R) * r * 0.88);
                c.line_to(m::sin(af * D2R) * r * (0.88 - l), -m::cos(af * D2R) * r * (0.88 - l));
                c.stroke();
                a += 5;
            }
            let mut a = 0i64;
            while a < 360 {
                c.save();
                c.rotate(a as f64 * D2R);
                txt(c, &card(a), 0.0, -r * 0.6, "#ecebe2", r * 0.17);
                c.restore();
                a += 30;
            }
            c.restore();
            c.set_fill_style("#ff9a20"); // lubber
            c.begin_path();
            c.move_to(r, r * 0.14);
            c.line_to(r - r * 0.07, r * 0.02);
            c.line_to(r + r * 0.07, r * 0.02);
            c.fill();
            needle(c, r, d.needles[0], r * 0.8, "#e8e4d4", r * 0.06, 0.2);
            needle(c, r, d.needles[1], r * 0.66, "#9fd0e8", r * 0.1, 0.5);
            hub(c, r, 0.11);
            flags(c, w, d);
        }
        GaugeKind::Alt => {
            if d.failed {
                return off(c);
            }
            needle(c, r, d.needles[0], r * 0.94, "#ecebe2", r * 0.03, 0.0);
            needle(c, r, d.needles[1], r * 0.5, "#ecebe2", r * 0.14, 0.12);
            needle(c, r, d.needles[2], r * 0.86, "#f2f2ea", r * 0.08, 0.2);
            hub(c, r, 0.1);
        }
        GaugeKind::Ts => {
            if d.failed {
                return off(c);
            }
            k::needle_full(c, r, d.needles[0], r * 0.8, "#f2f2ea", r * 0.09, 0.1, r, r * 1.05);
            let [bx, by] = p2(r, r * 0.62, d.ball.expect("the slip ball"));
            c.set_fill_style("#0a0a0a");
            c.begin_path();
            c.arc(bx, by, r * 0.085, 0.0, TAU);
            c.fill();
            for kk in [-8.0, 8.0] {
                k::radial(c, r, 180.0 + kk, "#111", r * 0.52, r * 0.72, r * 0.02);
            }
            flags(c, w, d);
        }
        GaugeKind::Tach => {
            // engine (N2) needle long with an E, rotor (NR) needle shorter with an R: married at 6600 / 324
            let (ae, ar) = (d.needles[0], d.needles[1]);
            needle(c, r, ae, r * 0.88, "#f2f2ea", r * 0.07, 0.2);
            needle(c, r, ar, r * 0.62, "#f2f2ea", r * 0.11, 0.2);
            let [ex, ey] = p2(r, r * 0.62, ae);
            let [rx, ry] = p2(r, r * 0.4, ar);
            txt(c, "E", ex, ey, "#111", r * 0.08);
            txt(c, "R", rx, ry, "#111", r * 0.08);
            hub(c, r, 0.11);
        }
        GaugeKind::N1 => {
            let u = d.sub.expect("the units hand");
            c.set_stroke_style("#f2f2ea");
            c.set_line_width(r * 0.03);
            c.begin_path();
            c.move_to(r, r * 1.3);
            c.line_to(r + m::sin(u * D2R) * r * 0.14, r * 1.3 - m::cos(u * D2R) * r * 0.14);
            c.stroke();
            needle(c, r, d.needles[0], r * 0.86, "#f2f2ea", r * 0.08, 0.2);
            hub(c, r, 0.09);
        }
        GaugeKind::Ralt => {
            // on = powered and not flickering: then no flag (Dial::flags); a needle while at or below 1500 ft
            let on = d.flags.is_empty();
            if !on || d.needles.is_empty() {
                c.set_fill_style("#222");
                c.begin_path();
                c.move_to(r, r);
                c.arc(r, r, r * 0.7, (ralt_map(1500.0) - 90.0) * D2R, (360.0 - 90.0) * D2R);
                c.fill();
            }
            if let Some(&a) = d.needles.first() {
                needle(c, r, a, r * 0.84, "#f2f2ea", r * 0.08, 0.2);
            }
            hub(c, r, 0.1);
            c.set_fill_style("#000");
            c.fill_rect(r * 0.62, r * 1.05, r * 0.76, r * 0.26);
            let readout = d.readout.as_deref().unwrap_or("----");
            txt(c, readout, r, r * 1.18, if on { "#ffb040" } else { "#333" }, r * 0.2);
            flags(c, w, d);
        }
        GaugeKind::Clk => {
            // the wall clock: the update keeps the hands (clock_hands of HueyCockpit::clock) in the dial
            needle(c, r, d.needles[0], r * 0.5, "#f2f2ea", r * 0.11, 0.2);
            needle(c, r, d.needles[1], r * 0.8, "#f2f2ea", r * 0.08, 0.2);
            needle(c, r, d.needles[2], r * 0.86, "#ff9a20", r * 0.03, 0.2);
            hub(c, r, 0.08);
        }
        GaugeKind::Cdi => {
            // course indicator: nothing tuned, so the NAV flag is in view and the bars are centred
            c.set_stroke_style("#ecebe2");
            c.set_line_width(r * 0.05);
            c.begin_path();
            c.move_to(r, r * 0.35);
            c.line_to(r, r * 1.65);
            c.stroke();
            c.set_line_width(r * 0.035);
            c.begin_path();
            c.move_to(r * 0.35, r);
            c.line_to(r * 1.65, r);
            c.stroke();
            flags(c, w, d);
        }
    }
}

// ------------------------------------------------------------------------------------------------ the static art

/// `art`: the panel decals in their fig. 2-4 places (hi-fi: the face is geometry, the art carries only decals).
fn draw_panel_art(c: &mut Ctx2d) {
    let pxm = 1000.0;
    let ax = |x: f64| (x + 0.96) * pxm;
    let ay = |y: f64| (0.27 - y) * pxm;
    c.clear_rect(0.0, 0.0, 1920.0, 700.0);
    let mut decal = |n: u32, lines: &[&str], s: f64| {
        let it = PANEL_ITEMS.iter().find(|i| i.n == n && i.id.is_none()).expect("decal item");
        let (x, y, w, h) = (it.x / 1000.0, it.y / 1000.0, it.w / 1000.0 * pxm, it.h / 1000.0 * pxm);
        c.set_fill_style("#d8d4c4");
        c.fill_rect(ax(x) - w / 2.0, ay(y) - h / 2.0, w, h);
        for (i, t) in lines.iter().enumerate() {
            let yy = ay(y) - h / 2.0 + (i as f64 + 0.8) * h / (lines.len() as f64 + 0.6);
            txt(c, t, ax(x), yy, "#151515", s);
        }
    };
    decal(
        28,
        &[
            "OPERATING LIMITS",
            "ROTOR 294 - 324 RPM",
            "ENGINE 6400 - 6600 RPM",
            "TORQUE 50 PSI   VNE 124 KIAS",
            "EGT 625°C CONT  760°C 10 SEC START",
        ],
        6.5,
    );
    decal(19, &["CARGO", "HOOK 4000 LB"], 8.0);
    decal(31, &["ENGINE CAUTION"], 8.0);
    decal(14, &["COMP", "CORR", "CARD", "N 000", "E 090"], 7.0);
    decal(34, &["T53-L-13B"], 7.0);
    decal(35, &["XMTR SEL"], 8.0);
}

/// A caption lamp's face (`lamp(...)`'s `mk(lit)`), by the lamp's key.
fn draw_lamp(c: &mut Ctx2d, key: &str, lit: bool) {
    // (w, h, text, on, off), ink '#111'
    let (w, h, text, on, offc) = match key {
        "fire" => (0.05, 0.026, "FIRE", "#ff2a14", "#3a0e08"),
        "rpm" => (0.05, 0.026, "RPM", "#ff2a14", "#3a0e08"),
        "mc" => (0.065, 0.026, "MASTER|CAUTION", "#ffaa18", "#2e2408"),
        "rpm2" => (0.05, 0.026, "INLET|FILTER", "#ffaa18", "#3a0e08"),
        "lock" => (0.075, 0.024, "RADAR", "#ffaa18", "#2e2408"),
        "msl" => (0.075, 0.024, "SAM", "#ff2a14", "#3a0e08"),
        "las" => (0.075, 0.024, "", "#40e0ff", "#08262c"),
        other => unreachable!("lamp {other}"),
    };
    let (ww, hh) = (m::round(w * 2400.0), m::round(h * 2400.0));
    c.set_fill_style(if lit { on } else { offc });
    c.fill_rect(0.0, 0.0, ww, hh);
    c.set_stroke_style("#000");
    c.set_line_width(4.0);
    c.stroke_rect(0.0, 0.0, ww, hh);
    let l: Vec<&str> = text.split('|').collect();
    let n = l.len() as f64;
    for (i, s) in l.iter().enumerate() {
        let y = hh / 2.0 + (i as f64 - (n - 1.0) / 2.0) * hh * 0.4;
        txt(c, s, ww / 2.0, y, if lit { "#111" } else { "#5c5650" }, hh * (if l.len() > 1 { 0.34 } else { 0.5 }));
    }
}

/// The APR-39 scope's idle CRT (range rings, cross, own-ship mark), as built.
fn draw_rwr_idle(c: &mut Ctx2d) {
    c.set_fill_style("#071209");
    c.fill_rect(0.0, 0.0, 192.0, 192.0);
    c.set_stroke_style("#1d4a24");
    c.set_line_width(2.0);
    for r in [30.0, 60.0, 88.0] {
        c.begin_path();
        c.arc(96.0, 96.0, r, 0.0, TAU);
        c.stroke();
    }
    c.begin_path();
    c.move_to(96.0, 6.0);
    c.line_to(96.0, 186.0);
    c.move_to(6.0, 96.0);
    c.line_to(186.0, 96.0);
    c.stroke();
    c.set_fill_style("#2c6a34");
    c.fill_rect(92.0, 88.0, 8.0, 16.0);
}

/// `drawCm(S)`: the M130 dispenser control panel: counters and the ARM lamp (`pw`: `S.volts > 18`).
fn draw_m130(c: &mut Ctx2d, pw: bool, d: Option<Dispenser>) {
    c.set_fill_style("#1e2122");
    c.fill_rect(0.0, 0.0, 240.0, 150.0);
    c.set_stroke_style("#4a4f52");
    c.set_line_width(4.0);
    c.stroke_rect(2.0, 2.0, 236.0, 146.0);
    txt(c, "M130  DISPENSER", 120.0, 22.0, "#d8d6cc", 19.0);
    let win = |c: &mut Ctx2d, x: f64, label: &str, n: u32| {
        c.set_fill_style("#060606");
        c.fill_rect(x - 46.0, 44.0, 92.0, 50.0);
        let s = if pw && d.is_some() { format!("{n:0>2}") } else { String::new() };
        k::txt_full(c, &s, x, 70.0, "#ffb02a", 38.0, "center", SANS, true);
        txt(c, label, x, 112.0, "#d8d6cc", 17.0);
    };
    win(c, 62.0, "FLARE", d.map_or(0, |d| d.flare));
    win(c, 178.0, "CHAFF", d.map_or(0, |d| d.chaff));
    c.set_fill_style(if pw { if d.is_some_and(|d| d.queued > 0) { "#ffe070" } else { "#3b8a3a" } } else { "#1a2a1a" });
    c.fill_rect(100.0, 124.0, 40.0, 18.0);
    txt(c, "ARM", 120.0, 134.0, "#111", 13.0);
}

/// The APR-39 control head's legend.
fn draw_apr39_legend(c: &mut Ctx2d) {
    c.set_fill_style("#1d1f20");
    c.fill_rect(0.0, 0.0, 240.0, 120.0);
    txt(c, "PWR", 66.0, 14.0, "#d8d6cc", 15.0);
    txt(c, "DSCRM", 174.0, 14.0, "#d8d6cc", 15.0);
    txt(c, "BRIL", 66.0, 106.0, "#d8d6cc", 15.0);
    txt(c, "AUDIO", 174.0, 106.0, "#d8d6cc", 15.0);
    txt(c, "APR-39", 120.0, 60.0, "#9a9d98", 14.0);
}

/// `plate(c, X, Y, x0, y0, x1, y1, title)`: a pedestal panel with its four Dzus fasteners (2000 px per metre).
#[allow(clippy::too_many_arguments)]
fn plate(
    c: &mut Ctx2d,
    xf: &dyn Fn(f64) -> f64,
    yf: &dyn Fn(f64) -> f64,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    title: &str,
) {
    c.set_fill_style("#222527");
    c.fill_rect(xf(x0), yf(y0), (x1 - x0) * 2000.0, (y0 - y1) * 2000.0);
    c.set_stroke_style("#43484b");
    c.set_line_width(3.0);
    c.stroke_rect(xf(x0), yf(y0), (x1 - x0) * 2000.0, (y0 - y1) * 2000.0);
    c.set_fill_style("#5a5e60");
    for [x, y] in
        [[x0 + 0.008, y0 - 0.008], [x1 - 0.008, y0 - 0.008], [x0 + 0.008, y1 + 0.008], [x1 - 0.008, y1 + 0.008]]
    {
        c.begin_path();
        c.arc(xf(x), yf(y), 5.0, 0.0, TAU);
        c.fill();
    }
    if !title.is_empty() {
        txt(c, title, xf((x0 + x1) / 2.0), yf(y0) + 26.0, "#e8e4d4", 26.0);
    }
}

/// `drawPedA()` (hi-fi): the pedestal's sloping face, fig. 2-6 lettering. `la`: the face's length (m).
fn draw_ped_a(c: &mut Ctx2d, la: f64) {
    let xf = |x: f64| (x + 0.17) * 2000.0;
    let yf = |y: f64| (la / 2.0 - y) * 2000.0;
    let l = |c: &mut Ctx2d, t: &str, x: f64, y: f64, s: f64, col: &str| txt(c, t, xf(x), yf(y), col, s * 1.45);
    const W: &str = "#e8e4d4";
    c.set_fill_style("#17191a");
    c.fill_rect(0.0, 0.0, 680.0, c.height() as f64);
    plate(c, &xf, &yf, -0.168, la / 2.0 - 0.002, 0.168, 0.088, "");
    l(c, "TEST", 0.125, 0.256, 14.0, W);
    l(c, "RESET", 0.125, 0.186, 14.0, W);
    plate(c, &xf, &yf, -0.168, 0.084, 0.168, -0.092, "");
    for (i, ch) in "ENGINE".chars().enumerate() {
        l(c, &ch.to_string(), -0.158, 0.05 - i as f64 * 0.02, 11.0, W);
    }
    l(c, "LOW RPM", -0.11, 0.07, 12.0, W);
    l(c, "AUDIO", -0.11, 0.058, 10.0, W);
    l(c, "OFF", -0.11, 0.003, 10.0, W);
    l(c, "MAIN  FUEL", 0.0, 0.07, 12.0, W);
    l(c, "ON", 0.0, 0.058, 10.0, W);
    l(c, "OFF", 0.0, 0.003, 10.0, W);
    l(c, "INT AUX FUEL", -0.1, -0.012, 10.0, W);
    l(c, "LEFT   RIGHT", -0.1, -0.024, 9.0, W);
    l(c, "OFF    OFF", -0.1, -0.078, 9.0, W);
    l(c, "DE-ICE", 0.0, -0.012, 11.0, W);
    l(c, "ON", 0.0, -0.024, 9.0, W);
    l(c, "OFF", 0.0, -0.078, 9.0, W);
    l(c, "GOV", 0.11, -0.012, 12.0, W);
    l(c, "AUTO", 0.11, -0.024, 9.0, W);
    l(c, "EMER", 0.11, -0.078, 10.0, "#ff8a5a");
    plate(c, &xf, &yf, -0.168, -0.096, 0.168, -la / 2.0 + 0.002, "");
    l(c, "CHIP DET", -0.125, -0.135, 11.0, W);
    l(c, "XMSN", -0.125, -0.15, 9.0, W);
    l(c, "BOTH   TAIL ROTOR", -0.125, -0.212, 8.0, W);
    l(c, "FORCE TRIM", -0.04, -0.135, 11.0, W);
    l(c, "ON", -0.04, -0.148, 10.0, W);
    l(c, "OFF", -0.04, -0.215, 10.0, W);
    l(c, "HYD CONT", 0.05, -0.135, 11.0, W);
    l(c, "ON", 0.05, -0.148, 10.0, W);
    l(c, "OFF", 0.05, -0.215, 10.0, W);
    c.set_fill_style("#1e4a9a");
    c.fill_rect(xf(0.095), yf(-0.126), 0.07 * 2000.0, 0.018 * 2000.0);
    l(c, "STAB AID", 0.13, -0.135, 10.0, "#fff");
    l(c, "(GAME)", 0.13, -0.232, 9.0, "#9ab");
}

/// The radio stack's panel names (`STACK`), per Dzus column.
const STACK: [[&str; 9]; 2] = [
    [
        "C-1611 INTERPHONE",
        "AN/ARC-51BX  UHF",
        "AN/ARC-131  FM",
        "AN/ARC-134  VHF",
        "AN/ARN-82  VOR",
        "AN/ARN-83  ADF",
        "AN/APX-72  IFF",
        "TSEC/KY-28",
        "C-6533 ICS",
    ],
    [
        "SIGNAL DIST",
        "COMPASS CONTROL",
        "AN/ARC-131  FM 2",
        "FM HOMING",
        "TRANSPONDER CODE",
        "MARKER BEACON",
        "CARGO / HOIST",
        "ARMAMENT",
        "SPARE",
    ],
];

/// `drawPedBhf(pw)`: the radio stack as two Dzus columns with the traced panel heights; the frequency windows lit
/// with power. `lb`: the face's length (m).
fn draw_ped_b(c: &mut Ctx2d, lb: f64, pw: bool) {
    let hc = c.height() as f64;
    let l = |c: &mut Ctx2d, t: &str, x: f64, y: f64, s: f64, col: &str| txt(c, t, x, y, col, s);
    c.set_fill_style("#121314");
    c.fill_rect(0.0, 0.0, 680.0, hc);
    const FREQ: [&str; 7] = ["", "251.0", "30.00", "121.50", "108.00", "0350", "1200"];
    for (ci, (_, panels)) in PEDESTAL_COLUMNS.iter().enumerate() {
        let tot = panels.iter().fold(0.0, |mm, q| m::max(mm, q.0 + q.1));
        let sy = hc / tot;
        let x0 = if ci != 0 { 342.0 } else { 4.0 };
        let w = 334.0;
        for (j, &(top, height)) in panels.iter().enumerate() {
            let y = top * sy;
            let h = height * sy - 4.0;
            let name = STACK[ci].get(j).copied().unwrap_or("");
            c.set_fill_style("#222527");
            c.fill_rect(x0, y + 2.0, w, h);
            c.set_stroke_style("#43484b");
            c.set_line_width(3.0);
            c.stroke_rect(x0, y + 2.0, w, h);
            c.set_fill_style("#6a6e70");
            for [dx, dy] in [[10.0, 10.0], [w - 10.0, 10.0], [10.0, h - 8.0], [w - 10.0, h - 8.0]] {
                c.begin_path();
                c.arc(x0 + dx, y + 2.0 + dy, 6.0, 0.0, TAU); // Dzus fasteners
                c.fill();
            }
            l(c, name, x0 + w / 2.0, y + 22.0, 19.0, "#e8e4d4");
            if h > 90.0 {
                c.set_fill_style("#050605");
                c.fill_rect(x0 + 70.0, y + 40.0, w - 140.0, m::min(54.0, h - 80.0));
                let f = if pw { FREQ.get(j).copied().unwrap_or("") } else { "" };
                l(
                    c,
                    f,
                    x0 + w / 2.0,
                    y + 40.0 + m::min(54.0, h - 80.0) / 2.0,
                    30.0,
                    if pw { "#ffb040" } else { "#2a2018" },
                );
            }
            for kx in [40.0, w - 40.0] {
                c.set_stroke_style("#555");
                c.set_line_width(3.0);
                c.begin_path();
                c.arc(x0 + kx, y + h / 2.0 + 12.0, m::min(26.0, h / 4.0), 0.0, TAU);
                c.stroke();
            }
        }
    }
    l(c, "LOGISTICS", 2000.0 * (0.12 + 0.17), 2000.0 * (lb / 2.0 - 0.13) - 34.0, 17.0, "#9cf");
    l(c, "CALL", 2000.0 * (0.12 + 0.17), 2000.0 * (lb / 2.0 - 0.13) + 34.0, 17.0, "#9cf");
}

/// `capLines`: each caption on one line, or split in two at the middle word.
fn cap_lines(t: &str) -> Vec<String> {
    let w: Vec<&str> = t.split(' ').collect();
    if w.len() < 2 {
        return vec![t.to_string()];
    }
    let kk = w.len().div_ceil(2);
    vec![w[..kk].join(" "), w[kk..].join(" ")]
}

/// `drawCaut(S)`: 4 columns x 5 rows of captions, amber when lit (`key`: bit i = [`CAPTIONS`] i).
fn draw_caution(c: &mut Ctx2d, key: i64) {
    c.set_fill_style("#060606");
    c.fill_rect(0.0, 0.0, 480.0, 320.0);
    for (i, cap) in CAPTIONS.iter().enumerate() {
        let x = (i % 4) as f64 * 120.0 + 3.0;
        let y = (i / 4) as f64 * 64.0 + 3.0;
        let on = key & (1 << i) != 0;
        c.set_fill_style(if on { "#f0a418" } else { "#1c1a16" });
        c.fill_rect(x, y, 114.0, 58.0);
        let lines = cap_lines(cap);
        let n = lines.len() as f64;
        for (kk, t) in lines.iter().enumerate() {
            let yy = y + 29.0 + (kk as f64 - (n - 1.0) / 2.0) * 20.0;
            txt(c, t, x + 57.0, yy, if on { "#1a1000" } else { "#4a463c" }, 15.0);
        }
    }
}

/// `drawCompass(S)`: the standby compass's card strip about the heading (rad).
fn draw_compass(c: &mut Ctx2d, hdg: f64) {
    let h = ((hdg / D2R) % 360.0 + 360.0) % 360.0;
    c.set_fill_style("#e8e2c8");
    c.fill_rect(0.0, 0.0, 160.0, 64.0);
    let mut d = ((h - 40.0) / 5.0).floor() * 5.0; // Math.floor: exact
    while d <= h + 40.0 {
        let x = 80.0 + (d - h) * 2.2;
        let dd = (d + 360.0) % 360.0;
        c.set_fill_style("#111");
        c.fill_rect(x - 1.0, 0.0, 2.0, if dd % 10.0 != 0.0 { 10.0 } else { 18.0 });
        if dd % 30.0 == 0.0 {
            let t = match dd as i64 {
                0 => "N".to_string(),
                90 => "E".to_string(),
                180 => "S".to_string(),
                270 => "W".to_string(),
                _ => js_num_str(dd / 10.0),
            };
            txt(c, &t, x, 40.0, "#111", 22.0);
        }
        d += 5.0;
    }
    c.set_fill_style("#c01810");
    c.fill_rect(79.0, 0.0, 3.0, 64.0);
}

/// `drawOverhead()`: the switch section's placards from the traced table (6 px per console mm; canvas y runs aft ->
/// forward, the lettering up = aft).
fn draw_overhead(c: &mut Ctx2d) {
    let opx = 6.0;
    let (w, h) = (1992.0, 2572.0);
    let y1 = OVERHEAD_PANELS[5].y1;
    let xf = |x: f64| (x + 166.0) * opx;
    let yf = |y: f64| (y1 - y) * opx;
    c.set_fill_style("#1d1f20");
    c.fill_rect(0.0, 0.0, w, h);
    let l = |c: &mut Ctx2d, t: &str, x: f64, y: f64, s: f64| txt(c, t, xf(x), yf(y), "#eeeadb", s);
    for q in OVERHEAD_PANELS.iter() {
        c.set_fill_style("#33373b");
        c.fill_rect(xf(q.x0), yf(q.y1), (q.x1 - q.x0) * opx, (q.y1 - q.y0) * opx);
        c.set_stroke_style("#4a5054");
        c.set_line_width(4.0);
        c.stroke_rect(xf(q.x0), yf(q.y1), (q.x1 - q.x0) * opx, (q.y1 - q.y0) * opx);
        c.set_fill_style("#6a6e70");
        for [x, y] in
            [[q.x0 + 5.0, q.y0 + 5.0], [q.x1 - 5.0, q.y0 + 5.0], [q.x0 + 5.0, q.y1 - 5.0], [q.x1 - 5.0, q.y1 - 5.0]]
        {
            c.begin_path();
            c.arc(xf(x), yf(y), 9.0, 0.0, TAU);
            c.fill();
        }
        if !q.title.is_empty() {
            // the panel name reads up the left edge, as the figure letters it
            c.save();
            c.translate(xf(q.x0 + 6.0), yf((q.y0 + q.y1) / 2.0));
            c.rotate(-PI / 2.0);
            txt(c, q.title, 0.0, 0.0, "#eeeadb", 34.0);
            c.restore();
        }
    }
    for it in OVERHEAD_ITEMS.iter() {
        let r = it.w / 2.0;
        let lb = it.labels;
        match it.kind {
            "toggle" => {
                let n = lb.len();
                let title = &lb[..n - 2];
                let (fwd, aft) = (lb[n - 2], lb[n - 1]);
                for (i, t) in title.iter().enumerate() {
                    l(c, t, it.x, it.y - r - 14.0 - (title.len() - 1 - i) as f64 * 8.0, 40.0);
                }
                l(c, fwd, it.x, it.y - r - 5.0, 34.0);
                l(c, aft, it.x, it.y + r + 6.0, 34.0);
                if it.id == "wiperSel" {
                    l(c, "BOTH", it.x + r + 12.0, it.y, 30.0);
                }
            }
            "rheostat" | "rotary" => {
                l(c, lb[0], it.x, it.y - r - 9.0, 42.0);
                if let Some(t) = lb.get(2).filter(|t| !t.is_empty()) {
                    l(c, t, it.x, it.y + r + 7.0, 36.0);
                }
                // position names round the knob, OFF first (counter-clockwise end)
                let pos: Vec<&str> = lb[1].split(' ').collect();
                let n = pos.len();
                let (a0, a1) = (-135.0, 135.0);
                for (i, t) in pos.iter().enumerate() {
                    let a = (a0 + (a1 - a0) * (if n > 1 { i as f64 / (n - 1) as f64 } else { 0.5 })) * D2R;
                    l(
                        c,
                        t,
                        it.x + m::sin(a) * (r + 9.0),
                        it.y - m::cos(a) * (r + 8.0),
                        if n > 4 { 26.0 } else { 32.0 },
                    );
                }
                c.set_stroke_style("#8a8d88");
                c.set_line_width(2.0);
                c.begin_path();
                c.arc(xf(it.x), yf(it.y), (r + 2.0) * opx, (a0 - 90.0) * D2R, (a1 - 90.0) * D2R);
                c.stroke();
            }
            "guard" => {
                l(c, lb[0], it.x, it.y - it.h / 2.0 - 8.0, 40.0);
                l(c, lb[1], it.x + it.w / 2.0 + 12.0, it.y - 16.0, 32.0);
                l(c, lb[2], it.x + it.w / 2.0 + 12.0, it.y + 2.0, 32.0);
                l(c, lb[3], it.x + it.w / 2.0 + 12.0, it.y + 20.0, 32.0);
            }
            other => unreachable!("overhead item kind {other}"),
        }
    }
}

/// fig. 2-8 ESSENTIAL BUS: 3 rows x 19 breakers.
const ESS: [[&str; 19]; 3] = [
    [
        "APR 39",
        "IFF",
        "XPNDR",
        "FM 1",
        "FM 2",
        "UHF",
        "VHF",
        "ADF",
        "VOR",
        "MKR BCN",
        "ICS PILOT",
        "ICS COPLT",
        "ICS CREW",
        "COMPASS",
        "TURN SLIP",
        "RADAR ALT",
        "GYRO",
        "FUEL QTY",
        "CARGO REL",
    ],
    [
        "NAV LTS",
        "FUS LTS",
        "ANTI COLL",
        "DOME LT",
        "CONSOLE PED LTS",
        "INST LTS",
        "CAUTION LTS",
        "FIRE DET",
        "RPM WARN",
        "LDG LT",
        "SEARCH LT",
        "SRCH LT CONT",
        "PITOT HTR",
        "WIPER PILOT",
        "WIPER COPLT",
        "HEATER",
        "BLEED AIR",
        "DC VM",
        "NVG LTS",
    ],
    [
        "BAT RELAY",
        "GEN FIELD",
        "GEN CONT",
        "STBY GEN",
        "NON ESS BUS",
        "MAIN INVTR PWR",
        "SPARE INVTR PWR",
        "INVTR CONT",
        "IGN",
        "START RELAY",
        "GOV CONT",
        "FUEL VALVE",
        "L FUEL BOOST",
        "R FUEL BOOST",
        "HYD CONT",
        "FORCE TRIM",
        "CHIP DET",
        "HOIST",
        "ARMT",
    ],
];

/// The DC circuit breaker panel (fig. 2-8), 4 px per mm.
fn draw_breakers(c: &mut Ctx2d) {
    let mm = 4.0;
    c.set_fill_style("#1d1f20");
    c.fill_rect(0.0, 0.0, 1328.0, 1840.0);
    let plate = |c: &mut Ctx2d, x0: f64, y0: f64, x1: f64, y1: f64, title: &str| {
        c.set_fill_style("#2a2d30");
        c.fill_rect(x0 * mm, y0 * mm, (x1 - x0) * mm, (y1 - y0) * mm);
        c.set_stroke_style("#4a5054");
        c.set_line_width(3.0);
        c.stroke_rect(x0 * mm, y0 * mm, (x1 - x0) * mm, (y1 - y0) * mm);
        c.set_fill_style("#6a6e70");
        for [x, y] in [[x0 + 5.0, y0 + 5.0], [x1 - 5.0, y0 + 5.0], [x0 + 5.0, y1 - 5.0], [x1 - 5.0, y1 - 5.0]] {
            c.begin_path();
            c.arc(x * mm, y * mm, 6.0, 0.0, TAU);
            c.fill();
        }
        if !title.is_empty() {
            txt(c, title, (x0 + x1) / 2.0 * mm, (y1 - 7.0) * mm, "#e8e4d4", 24.0);
        }
    };
    let cb_at = |c: &mut Ctx2d, x: f64, y: f64, label: &str| {
        c.set_fill_style("#0e0f10");
        c.begin_path();
        c.arc(x * mm, y * mm, 5.5 * mm, 0.0, TAU);
        c.fill();
        txt(c, label, x * mm, (y + 11.0) * mm, "#e6e2d2", 17.0);
    };
    plate(c, 4.0, 2.0, 328.0, 200.0, "ESSENTIAL BUS");
    for (r, row) in ESS.iter().enumerate() {
        for (i, name) in row.iter().enumerate() {
            let lab: Vec<&str> = name.split(' ').collect();
            let (x, y) = (14.0 + i as f64 * 16.6, 24.0 + r as f64 * 58.0);
            cb_at(c, x, y, lab[0]);
            if lab.len() > 1 && !lab[1].is_empty() {
                txt(c, &lab[1..].join(" "), x * mm, (y + 18.0) * mm, "#e6e2d2", 17.0);
            }
        }
    }
    plate(c, 4.0, 206.0, 120.0, 300.0, "28VAC BUS");
    for (i, t) in ["FUEL", "TORQUE", "XMSN", "ENG", "COURSE", "DME"].iter().enumerate() {
        cb_at(c, 16.0 + i as f64 * 18.0, 232.0, t);
    }
    txt(c, "PRESSURE", 44.0 * mm, 262.0 * mm, "#9a9d98", 12.0);
    plate(c, 126.0, 206.0, 268.0, 300.0, "115VAC BUS");
    for (i, t) in ["PILOT", "COPLT", "GYRO", "FUEL", "28V", "FAIL", "APR 39"].iter().enumerate() {
        cb_at(c, 138.0 + i as f64 * 19.0, 232.0, t);
    }
    for (i, t) in ["ATTD", "ATTD", "CMPS", "QTY", "TRANS", "RELAY", ""].iter().enumerate() {
        txt(c, t, (138.0 + i as f64 * 19.0) * mm, 254.0 * mm, "#d8d4c4", 12.0);
    }
    plate(c, 274.0, 206.0, 328.0, 300.0, "NON ESS");
    for (i, t) in ["BLKT", "BLKT", "TILT"].iter().enumerate() {
        cb_at(c, 286.0 + i as f64 * 15.0, 232.0, t);
    }
    plate(c, 4.0, 306.0, 328.0, 458.0, "");
    txt(c, "DC CIRCUIT BREAKERS", 166.0 * mm, 440.0 * mm, "#9a9d98", 22.0);
    txt(c, "UH-1H   28 VDC ESSENTIAL BUS", 166.0 * mm, 420.0 * mm, "#9a9d98", 18.0);
}

/// The collective switch box's placard (6 px per mm).
fn draw_collective_placard(c: &mut Ctx2d) {
    c.set_fill_style("#45494c");
    c.fill_rect(0.0, 0.0, 396.0, 510.0);
    let l = |c: &mut Ctx2d, t: &str, x: f64, y: f64, sz: f64| txt(c, t, x * 1.5, y * 1.5, "#eeeadb", sz);
    l(c, "GOV RPM", 66.0, 20.0, 26.0);
    l(c, "INCR", 66.0, 44.0, 24.0);
    l(c, "DECR", 66.0, 190.0, 24.0);
    l(c, "LDG LT", 198.0, 20.0, 26.0);
    l(c, "ON", 198.0, 44.0, 24.0);
    l(c, "OFF", 198.0, 190.0, 24.0);
    l(c, "SEARCH LT", 198.0, 214.0, 24.0);
    l(c, "ON", 198.0, 236.0, 22.0);
    l(c, "OFF", 198.0, 282.0, 22.0);
    l(c, "STOW", 198.0, 318.0, 22.0);
    l(c, "EXT", 66.0, 212.0, 22.0);
    l(c, "L", 24.0, 272.0, 22.0);
    l(c, "R", 108.0, 272.0, 22.0);
    l(c, "RET", 66.0, 322.0, 22.0);
}

// ------------------------------------------------------------------------------------------------ the contract

impl HueyCockpit {
    /// Every canvas texture the cockpit's materials name, in creation order (`hueycockpit.*`, the sight's
    /// `hueysight.*`): the names [`HueyCockpit::draw_canvas`] answers.
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.name.clone()).collect()
    }

    /// The static face of gauge `i` (`gauge(key, size, face, dyn)`'s `bg`), `None` for the attitude indicators and
    /// the RMIs (drawn whole every time). Drawn once and kept, as the JS keeps its `bg` canvas.
    pub fn gauge_face(&self, i: usize) -> Option<Arc<Tape>> {
        self.faces
            .get_or_init(|| {
                self.gauges
                    .iter()
                    .map(|g| {
                        let base = g.key.trim_end_matches('2');
                        if matches!(base, "adi" | "rmi") {
                            return None;
                        }
                        let mut c = Ctx2d::new(g.size, g.size);
                        draw_face(&mut c, base, g.size as f64);
                        Some(Arc::new(c.into_tape()))
                    })
                    .collect()
            })
            .get(i)
            .cloned()
            .flatten()
    }

    /// The named canvas as the JS would have it now (a static face always the same; a redrawn one as its last
    /// redraw left it; a canvas the JS has not drawn on yet, blank). `None` for a name the cockpit does not have.
    /// `measure` is the program's font metrics (`Ctx2d::with_measure`); no drawing here lays text out by measure.
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let cv = self.canvases.iter().find(|c| c.name == name)?;
        let mut c = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        let short = name.strip_prefix("hueycockpit.").unwrap_or(name);
        if let Some(key) = short.strip_prefix("gauge.") {
            let i = self.gauges.iter().position(|g| g.key == key)?;
            if let Some(d) = &self.drawn_dials[i] {
                let w = self.gauges[i].size as f64;
                if let Some(face) = self.gauge_face(i) {
                    c.clear_rect(0.0, 0.0, w, w);
                    c.draw_image(&face, 0.0, 0.0);
                }
                draw_dyn(&mut c, self.gauges[i].kind, w, d);
            }
        } else if let Some(rest) = short.strip_prefix("lamp.") {
            let (key, state) = rest.split_once('.')?;
            draw_lamp(&mut c, key, state == "on");
        } else {
            match short {
                "compass" => {
                    if let Some(h) = self.compass_hdg {
                        draw_compass(&mut c, h);
                    }
                }
                "panelArt" => draw_panel_art(&mut c),
                "rwr" => match &self.rwr_drawn {
                    None => draw_rwr_idle(&mut c),
                    Some(r) => draw_rwr(&mut c, 192.0, &r.threats, r.yaw, r.t, "apr39", r.power),
                },
                "m130" => draw_m130(&mut c, self.cm_drawn.0, self.cm_drawn.1),
                "apr39Legend" => draw_apr39_legend(&mut c),
                "pedestalA" => draw_ped_a(&mut c, self.la),
                "pedestalB" => draw_ped_b(&mut c, self.lb, self.ped_pw.unwrap_or(false)),
                "caution" => {
                    if self.caution_key >= 0 {
                        draw_caution(&mut c, self.caution_key);
                    }
                }
                "overhead" => draw_overhead(&mut c),
                "breakers" => draw_breakers(&mut c),
                "collectivePlacard" => draw_collective_placard(&mut c),
                "hueysight.decal" | "hueysight.drum" => crate::hueysight::draw_sight_canvas(&mut c, name),
                _ => return None,
            }
        }
        Some(c.into_tape())
    }
}
