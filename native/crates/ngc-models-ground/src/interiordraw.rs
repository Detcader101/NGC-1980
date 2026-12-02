//! The drawing half of `game/js/units/wheeled/interior.js`: the dial kit (`P`, `dial`, `needle`, `odo`, `plate`,
//! `shiftPattern`, `lampDot`, `toggleSw`) and the three instrument panels' `draw(c, W, H, L, bg, spec)` (the M151A2's,
//! the M35A2's, the civilian binnacle), as recorded calls on an `ngc_canvas::Ctx2d`. The panel canvas is the
//! background canvas (drawn once at the build, with `Math.random` paint wear) drawn over with the live gauges from the
//! look: [`crate::interior::Interior::draw_canvas`].

use crate::canvas::SANS;
use crate::modelkit::Look;
use ngc_canvas::Ctx2d;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use std::f64::consts::PI;

const TAU: f64 = PI * 2.0;
const D2R: f64 = PI / 180.0;
const MPH: f64 = 0.621371;

fn n(v: f64) -> String {
    js_num_str(v)
}

/// `F(c)`: °C to °F
fn f_of(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

/// `P(cx, cy, r, aDeg)`: a point on a dial (degrees clockwise from 12).
fn p(cx: f64, cy: f64, r: f64, a_deg: f64) -> (f64, f64) {
    let a = (a_deg - 90.0) * D2R;
    (cx + m::cos(a) * r, cy + m::sin(a) * r)
}

/// `dial(c, cx, cy, R, o)`'s options; a zero is the JS's absent key where the JS reads it with `||` (`major`, `minor`,
/// `ls`, `lr`), `None` where it reads it with `??` (`ty`).
#[derive(Clone, Debug, Default)]
pub struct DialO {
    pub v0: f64,
    pub v1: f64,
    pub a0: f64,
    pub a1: f64,
    pub major: f64,
    pub minor: f64,
    pub labels: Vec<(f64, String)>,
    pub title: &'static str,
    pub bands: Vec<(f64, f64, &'static str)>,
    pub ty: Option<f64>,
    pub ls: f64,
    pub lr: f64,
}

impl DialO {
    /// the dial's `map`: value -> degrees
    pub fn map(&self, v: f64) -> f64 {
        self.a0 + (v - self.v0) / (self.v1 - self.v0) * (self.a1 - self.a0)
    }
}

fn or(v: f64, d: f64) -> f64 {
    if v != 0.0 && !v.is_nan() { v } else { d }
}

/// `dial(c, cx, cy, R, o)`: bezel, face, bands, ticks, labels, title; returns the map (here: `o.map`).
pub fn dial(c: &mut Ctx2d, cx: f64, cy: f64, r: f64, o: &DialO) {
    c.set_fill_style("#262823");
    c.begin_path();
    c.arc(cx, cy, r * 1.12, 0.0, TAU);
    c.fill();
    c.set_fill_style("#0d0e0c");
    c.begin_path();
    c.arc(cx, cy, r, 0.0, TAU);
    c.fill();
    for &(va, vb, col) in &o.bands {
        c.set_stroke_style(col);
        c.set_line_width(r * 0.1);
        c.begin_path();
        c.arc(cx, cy, r * 0.84, (o.map(va) - 90.0) * D2R, (o.map(vb) - 90.0) * D2R);
        c.stroke();
    }
    c.set_stroke_style("#e8e4d4");
    if o.major != 0.0 && !o.major.is_nan() {
        let step = or(o.minor, o.major);
        let mut v = o.v0;
        while v <= o.v1 + 1e-6 {
            let maj = (v / o.major - m::round(v / o.major)).abs() < 1e-4;
            let (x0, y0) = p(cx, cy, r * (if maj { 0.72 } else { 0.8 }), o.map(v));
            let (x1, y1) = p(cx, cy, r * 0.92, o.map(v));
            c.set_line_width(if maj { r * 0.045 } else { r * 0.022 });
            c.begin_path();
            c.move_to(x0, y0);
            c.line_to(x1, y1);
            c.stroke();
            v += step;
        }
    }
    c.set_fill_style("#e8e4d4");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    for (v, t) in &o.labels {
        let (x, y) = p(cx, cy, r * or(o.lr, 0.55), o.map(*v));
        c.set_font(&format!("bold {}px {SANS}", n(m::round(r * or(o.ls, 0.2)))));
        c.fill_text(t, x, y);
    }
    if !o.title.is_empty() {
        c.set_font(&format!("bold {}px {SANS}", n(m::round(r * 0.15))));
        c.set_fill_style("#c8c4b0");
        c.fill_text(o.title, cx, cy + r * o.ty.unwrap_or(0.42));
    }
}

/// `needle(c, cx, cy, R, aDeg, col = '#f0ede0', len = 0.82)`
pub fn needle(c: &mut Ctx2d, cx: f64, cy: f64, r: f64, a_deg: f64, col: &str, len: f64) {
    c.save();
    c.translate(cx, cy);
    c.rotate(a_deg * D2R);
    c.set_fill_style(col);
    c.begin_path();
    c.move_to(-r * 0.04, r * 0.18);
    c.line_to(-r * 0.018, -r * len);
    c.line_to(r * 0.018, -r * len);
    c.line_to(r * 0.04, r * 0.18);
    c.close_path();
    c.fill();
    c.restore();
    c.set_fill_style("#2b2c28");
    c.begin_path();
    c.arc(cx, cy, r * 0.09, 0.0, TAU);
    c.fill();
}

/// `odo(c, cx, cy, w, h, val)`: six drums, the last white on black.
pub fn odo(c: &mut Ctx2d, cx: f64, cy: f64, w: f64, h: f64, val: f64) {
    let digits = n(val.floor());
    let s: Vec<u16> = {
        let u: Vec<u16> = digits.encode_utf16().collect();
        let mut pad = vec![b'0' as u16; 6usize.saturating_sub(u.len())];
        pad.extend(u);
        pad
    };
    c.set_fill_style("#050505");
    c.fill_rect(cx - w / 2.0, cy - h / 2.0, w, h);
    c.set_font(&format!("bold {}px {SANS}", n(m::round(h * 0.78))));
    c.set_text_align("center");
    c.set_text_baseline("middle");
    for i in 0..6 {
        c.set_fill_style(if i == 5 { "#d8d0c0" } else { "#e8e4d8" });
        if i == 5 {
            c.set_fill_style("#e8e4d8");
            c.fill_rect(cx - w / 2.0 + w * 5.0 / 6.0, cy - h / 2.0, w / 6.0, h);
            c.set_fill_style("#111");
        }
        let ch = String::from_utf16_lossy(&s[i..i + 1]);
        c.fill_text(&ch, cx - w / 2.0 + w * (i as f64 + 0.5) / 6.0, cy + 1.0);
    }
}

/// A line of a plate: text, size (`l.s || 11`), bold.
pub struct Line(pub &'static str, pub f64, pub bool);

/// `plate(c, x, y, w, h, lines, bg = '#1f201b', fg = '#d8d4c0')`
#[allow(clippy::too_many_arguments)]
pub fn plate(c: &mut Ctx2d, x: f64, y: f64, w: f64, h: f64, lines: &[Line], bg: &str, fg: &str) {
    c.set_fill_style(bg);
    c.fill_rect(x, y, w, h);
    c.set_stroke_style("#6a6a5a");
    c.set_line_width(2.0);
    c.stroke_rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0);
    c.set_fill_style("#777");
    for (px, py) in [(x + 5.0, y + 5.0), (x + w - 5.0, y + 5.0), (x + 5.0, y + h - 5.0), (x + w - 5.0, y + h - 5.0)] {
        c.begin_path();
        c.arc(px, py, 2.2, 0.0, TAU);
        c.fill();
    }
    c.set_fill_style(fg);
    c.set_text_align("center");
    c.set_text_baseline("middle");
    let k = lines.len() as f64;
    for (i, l) in lines.iter().enumerate() {
        c.set_font(&format!("{}{}px {SANS}", if l.2 { "bold " } else { "" }, n(or(l.1, 11.0))));
        c.fill_text(l.0, x + w / 2.0, y + (i as f64 + 0.7) * h / (k + 0.4));
    }
}

const PLATE_BG: &str = "#1f201b";
const PLATE_FG: &str = "#d8d4c0";

/// `shiftPattern(c, x, y, w, h, gears, title)`
#[allow(clippy::too_many_arguments)]
pub fn shift_pattern(c: &mut Ctx2d, x: f64, y: f64, w: f64, h: f64, gears: &[(&str, &str)], title: &'static str) {
    plate(c, x, y, w, h, &[Line(title, 10.0, true)], PLATE_BG, PLATE_FG);
    c.set_stroke_style("#d8d4c0");
    c.set_line_width(2.0);
    c.set_font(&format!("bold 13px {SANS}"));
    c.set_fill_style("#d8d4c0");
    c.set_text_align("center");
    let cols = gears.len() as f64;
    let gx = |i: f64| x + w * (0.2 + 0.6 * i / m::max(1.0, cols - 1.0));
    let (yt, yb) = (y + h * 0.42, y + h * 0.86);
    let ym = (yt + yb) / 2.0;
    c.begin_path();
    c.move_to(gx(0.0), ym);
    c.line_to(gx(cols - 1.0), ym);
    c.stroke();
    for (i, &(top, bot)) in gears.iter().enumerate() {
        let i = i as f64;
        c.begin_path();
        c.move_to(gx(i), if !top.is_empty() { yt + 6.0 } else { ym });
        c.line_to(gx(i), if !bot.is_empty() { yb - 6.0 } else { ym });
        c.stroke();
        if !top.is_empty() {
            c.fill_text(top, gx(i), yt);
        }
        if !bot.is_empty() {
            c.fill_text(bot, gx(i), yb + 2.0);
        }
    }
}

/// `lampDot(c, x, y, r, on, col, label)`
#[allow(clippy::too_many_arguments)]
pub fn lamp_dot(c: &mut Ctx2d, x: f64, y: f64, r: f64, on: bool, col: &str, label: &str) {
    c.set_fill_style("#1a1a18");
    c.begin_path();
    c.arc(x, y, r * 1.25, 0.0, TAU);
    c.fill();
    c.set_fill_style(if on { col } else { "#3a3530" });
    c.begin_path();
    c.arc(x, y, r, 0.0, TAU);
    c.fill();
    if on {
        c.set_fill_style("rgba(255,255,255,0.35)");
        c.begin_path();
        c.arc(x - r * 0.3, y - r * 0.3, r * 0.35, 0.0, TAU);
        c.fill();
    }
    if !label.is_empty() {
        c.set_fill_style("#c8c4b0");
        c.set_font(&format!("bold {}px {SANS}", n(m::round(r * 0.9))));
        c.set_text_align("center");
        c.fill_text(label, x, y + r * 2.1);
    }
}

/// `toggleSw(c, x, y, s, on, label)`
pub fn toggle_sw(c: &mut Ctx2d, x: f64, y: f64, s: f64, on: bool, label: &str) {
    c.set_fill_style("#3a3b35");
    c.begin_path();
    c.arc(x, y, s, 0.0, TAU);
    c.fill();
    c.set_fill_style("#b8b8b0");
    c.fill_rect(x - s * 0.18, if on { y - s * 1.3 } else { y }, s * 0.36, s * 1.3);
    if !label.is_empty() {
        c.set_fill_style("#c8c4b0");
        c.set_font(&format!("bold {}px {SANS}", n(m::round(s * 0.75))));
        c.set_text_align("center");
        c.fill_text(label, x, y + s * 2.2);
    }
}

fn labels(vs: &[f64]) -> Vec<(f64, String)> {
    vs.iter().map(|&v| (v, n(v))).collect()
}
fn lab(v: &[(f64, &str)]) -> Vec<(f64, String)> {
    v.iter().map(|&(a, b)| (a, b.to_string())).collect()
}

/// What the civilian binnacle reads of the spec: `spec.id`, `spec.published?.vmax`, `spec.engine.aircooled`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CivSpec {
    pub id: &'static str,
    pub vmax: f64,
    pub aircooled: bool,
}

/// Which panel: `PANELS.m151`, `PANELS.m35` or `PANELS.civ` (with the car's spec).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Panel {
    M151,
    M35,
    Civ(CivSpec),
}

/// `PANELS[..].draw(c, W, H, null, true, spec)`: the background part (plates, the cluster's bezel).
pub fn draw_bg(c: &mut Ctx2d, panel: Panel, _w: f64, h: f64) {
    match panel {
        Panel::M151 => {
            let (cbg, cfg) = ("#3a2a10", "#f0c020");
            plate(
                c,
                690.0,
                16.0,
                170.0,
                52.0,
                &[
                    Line("CAUTION", 11.0, true),
                    Line("TIRE CHAIN INSTALLATION", 8.0, false),
                    Line("SEE TM 9-2320-218-10", 8.0, false),
                ],
                cbg,
                cfg,
            );
            plate(
                c,
                690.0,
                74.0,
                170.0,
                60.0,
                &[
                    Line("CAUTION", 11.0, true),
                    Line("DO NOT TURN SHARPLY AT SPEED", 8.0, false),
                    Line("VEHICLE MAY OVERTURN", 8.0, false),
                ],
                cbg,
                cfg,
            );
            plate(
                c,
                900.0,
                14.0,
                190.0,
                70.0,
                &[
                    Line("TRUCK, UTILITY: 1/4 TON 4X4 M151A2", 9.0, true),
                    Line("FSN 2320-177-9258   FORD MOTOR CO", 8.0, false),
                    Line("TM 9-2320-218-10 / -20 / LO -12", 8.0, false),
                ],
                PLATE_BG,
                PLATE_FG,
            );
            plate(
                c,
                900.0,
                88.0,
                60.0,
                96.0,
                &[Line("FRONT", 8.0, true), Line("DRIVE", 8.0, true), Line("IN", 9.0, false), Line("OUT", 9.0, false)],
                PLATE_BG,
                PLATE_FG,
            );
            shift_pattern(c, 964.0, 88.0, 126.0, 96.0, &[("1", "2"), ("3", "4"), ("R", "")], "TRANSMISSION");
            plate(
                c,
                900.0,
                188.0,
                190.0,
                40.0,
                &[Line("DISENGAGE FRONT AXLE DRIVE", 8.0, true), Line("WHEN ON HARD SURFACE", 8.0, false)],
                PLATE_BG,
                PLATE_FG,
            );
            for i in 0..16 {
                let x = 30.0 + i as f64 * 68.0;
                c.set_fill_style("rgba(0,0,0,0.25)");
                c.begin_path();
                c.arc(x, 8.0, 3.0, 0.0, TAU);
                c.fill();
                c.begin_path();
                c.arc(x, h - 8.0, 3.0, 0.0, TAU);
                c.fill();
            }
            c.set_fill_style("#2c3020");
            c.fill_rect(452.0, 26.0, 250.0, 196.0);
            c.set_stroke_style("#5a5e48");
            c.set_line_width(3.0);
            c.stroke_rect(452.0, 26.0, 250.0, 196.0); // the cluster's bezel plate
        }
        Panel::M35 => {
            shift_pattern(
                c,
                840.0,
                18.0,
                190.0,
                104.0,
                &[("R", "1"), ("2", "3"), ("4", "5")],
                "TRANSMISSION (2-5 SYNCHRO)",
            );
            plate(
                c,
                1040.0,
                18.0,
                220.0,
                104.0,
                &[
                    Line("TRANSFER", 12.0, true),
                    Line("HIGH  -  N  -  LOW", 11.0, false),
                    Line("FRONT AXLE ENGAGES AUTOMATICALLY", 8.0, false),
                    Line("(SPRAG) - LOCKED IN LOW RANGE", 8.0, false),
                ],
                PLATE_BG,
                PLATE_FG,
            );
            plate(
                c,
                840.0,
                132.0,
                420.0,
                50.0,
                &[
                    Line("TRUCK, CARGO, 2 1/2 TON, 6X6, M35A2  -  MULTIFUEL", 11.0, true),
                    Line("GOVERNED 2600 RPM   MAX 56 MPH   FORD 30 IN (72 IN W/ KIT)", 9.0, false),
                ],
                PLATE_BG,
                PLATE_FG,
            );
            plate(
                c,
                840.0,
                190.0,
                420.0,
                50.0,
                &[
                    Line("CAUTION: DO NOT MOVE VEHICLE UNTIL AIR PRESSURE", 10.0, true),
                    Line("REACHES 65 PSI  -  LOW AIR BUZZER BELOW 60 PSI", 9.0, false),
                ],
                "#3a2a10",
                "#f0c020",
            );
        }
        Panel::Civ(_) => {}
    }
}

/// `g(x, y, r, o, v)` of the panels: a dial with `ls` / `lr` set and its needle at `v`.
fn gauge(c: &mut Ctx2d, x: f64, y: f64, r: f64, mut o: DialO, ls: f64, lr: f64, v: f64) {
    o.ls = ls;
    o.lr = lr;
    dial(c, x, y, r, &o);
    needle(c, x, y, r, o.map(v), "#f0ede0", 0.82);
}

fn bat_gen(l: &Look) -> f64 {
    if l.running && l.generator {
        0.83
    } else if l.battery > 0.5 {
        0.5
    } else {
        0.2
    }
}

/// `PANELS[..].draw(c, W, H, L, false, spec)`: the live gauges from the look.
pub fn draw_live(c: &mut Ctx2d, panel: Panel, l: &Look) {
    let tri = |v0, v1, title, ty| DialO {
        v0,
        v1,
        a0: -60.0,
        a1: 60.0,
        bands: vec![(0.0, 0.33, "#b02a18"), (0.33, 0.66, "#d8a020"), (0.66, 1.0, "#3a9a40")],
        title,
        ty: Some(ty),
        ..DialO::default()
    };
    match panel {
        Panel::M151 => {
            let g = |c: &mut Ctx2d, x, y, r, o, v| gauge(c, x, y, r, o, 0.24, 0.56, v);
            g(
                c,
                497.0,
                70.0,
                38.0,
                DialO {
                    v0: 0.0,
                    v1: 1.0,
                    a0: -60.0,
                    a1: 60.0,
                    major: 0.25,
                    labels: lab(&[(0.0, "E"), (0.5, "1/2"), (1.0, "F")]),
                    title: "LEVEL",
                    bands: vec![(0.0, 0.12, "#b03020")],
                    ..DialO::default()
                },
                l.fuel,
            );
            let (sx, sy, sr) = (590.0, 78.0, 50.0);
            let sm = DialO {
                v0: 0.0,
                v1: 70.0,
                a0: -135.0,
                a1: 135.0,
                major: 10.0,
                minor: 5.0,
                labels: labels(&[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0]),
                title: "MPH",
                ty: Some(0.62),
                ls: 0.17,
                ..DialO::default()
            };
            dial(c, sx, sy, sr, &sm);
            odo(c, sx, sy + 22.0, 56.0, 12.0, l.odo / 1609.34);
            needle(c, sx, sy, sr, sm.map(l.kmh.abs() * MPH), "#f0ede0", 0.82);
            g(
                c,
                497.0,
                172.0,
                38.0,
                DialO {
                    v0: 0.0,
                    v1: 80.0,
                    a0: -60.0,
                    a1: 60.0,
                    major: 20.0,
                    minor: 10.0,
                    labels: lab(&[(0.0, "0"), (40.0, "40"), (80.0, "80")]),
                    title: "PRESS",
                    bands: vec![(0.0, 8.0, "#c03020")],
                    ..DialO::default()
                },
                l.oil,
            );
            g(
                c,
                590.0,
                172.0,
                38.0,
                DialO {
                    v0: 100.0,
                    v1: 250.0,
                    a0: -60.0,
                    a1: 60.0,
                    major: 50.0,
                    minor: 25.0,
                    labels: lab(&[(100.0, "100"), (180.0, "180"), (250.0, "250")]),
                    title: "TEMP °F",
                    bands: vec![(160.0, 200.0, "#3a9a40"), (225.0, 250.0, "#c03020")],
                    ..DialO::default()
                },
                f_of(l.temp),
            );
            let bm = tri(0.0, 1.0, "BAT-GEN", 0.6);
            dial(c, 668.0, 172.0, 26.0, &bm);
            needle(c, 668.0, 172.0, 26.0, bm.map(bat_gen(l)), "#f0ede0", 0.82);
            // left of the wheel: the rotary ignition (OFF / ON / START) and the main light switch with the panel light
            c.set_fill_style("#20211d");
            c.begin_path();
            c.arc(63.0, 70.0, 20.0, 0.0, TAU);
            c.fill();
            c.save();
            c.translate(63.0, 70.0);
            c.rotate(if l.starter {
                0.9
            } else if l.ignition {
                0.4
            } else {
                -0.4
            });
            c.set_fill_style("#c8c4b0");
            c.fill_rect(-3.0, -17.0, 6.0, 21.0);
            c.restore();
            c.set_fill_style("#c8c4b0");
            c.set_font(&format!("bold 10px {SANS}"));
            c.set_text_align("center");
            c.fill_text("OFF  ON  START", 63.0, 104.0);
            c.set_fill_style("#2c3020");
            c.fill_rect(88.0, 140.0, 124.0, 74.0);
            c.set_stroke_style("#5a5e48");
            c.set_line_width(2.0);
            c.stroke_rect(88.0, 140.0, 124.0, 74.0);
            toggle_sw(c, 118.0, 170.0, 12.0, l.lights, "LIGHTS");
            toggle_sw(c, 181.0, 170.0, 10.0, l.lights, "PANEL");
            lamp_dot(c, 720.0, 205.0, 8.0, l.running && l.oil < 8.0, "#ff3020", "OIL");
            lamp_dot(c, 750.0, 205.0, 8.0, l.fire > 0.0, "#ff6010", "FIRE");
            lamp_dot(c, 790.0, 205.0, 9.0, l.fwd, "#f0b020", "4WD");
        }
        Panel::M35 => {
            let (sx, sy, sr) = (230.0, 112.0, 82.0);
            let sm = DialO {
                v0: 0.0,
                v1: 60.0,
                a0: -135.0,
                a1: 135.0,
                major: 10.0,
                minor: 5.0,
                labels: labels(&[0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0]),
                title: "MPH",
                ty: Some(0.62),
                ls: 0.17,
                ..DialO::default()
            };
            dial(c, sx, sy, sr, &sm);
            odo(c, sx, sy + 34.0, 76.0, 16.0, l.odo / 1609.34);
            needle(c, sx, sy, sr, sm.map(l.kmh.abs() * MPH), "#f0ede0", 0.82);
            let tm = DialO {
                v0: 0.0,
                v1: 35.0,
                a0: -135.0,
                a1: 135.0,
                major: 5.0,
                minor: 1.0,
                labels: labels(&[0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 35.0]),
                title: "RPM x100",
                ty: Some(0.6),
                ls: 0.17,
                bands: vec![(26.0, 28.5, "#d8a020"), (28.5, 35.0, "#c03020")],
                ..DialO::default()
            };
            dial(c, 410.0, 112.0, 74.0, &tm);
            needle(c, 410.0, 112.0, 74.0, tm.map(l.rpm / 100.0), "#f0ede0", 0.82);
            let g = |c: &mut Ctx2d, x, y, o, v| gauge(c, x, y, 44.0, o, 0.24, 0.56, v);
            let small = |v0, v1, major, minor, lb: &[(f64, &str)], title, bands: Vec<(f64, f64, &'static str)>| DialO {
                v0,
                v1,
                a0: -60.0,
                a1: 60.0,
                major,
                minor,
                labels: lab(lb),
                title,
                bands,
                ..DialO::default()
            };
            g(
                c,
                560.0,
                70.0,
                small(
                    0.0,
                    150.0,
                    50.0,
                    25.0,
                    &[(0.0, "0"), (75.0, "75"), (150.0, "150")],
                    "AIR PSI",
                    vec![(0.0, 60.0, "#c03020")],
                ),
                l.air,
            );
            g(
                c,
                660.0,
                70.0,
                small(
                    0.0,
                    80.0,
                    20.0,
                    10.0,
                    &[(0.0, "0"), (40.0, "40"), (80.0, "80")],
                    "OIL PSI",
                    vec![(0.0, 10.0, "#c03020")],
                ),
                l.oil,
            );
            g(
                c,
                560.0,
                180.0,
                small(
                    100.0,
                    250.0,
                    50.0,
                    25.0,
                    &[(100.0, "100"), (180.0, "180"), (250.0, "250")],
                    "WATER °F",
                    vec![(160.0, 200.0, "#3a9a40"), (225.0, 250.0, "#c03020")],
                ),
                f_of(l.temp),
            );
            g(
                c,
                660.0,
                180.0,
                small(
                    0.0,
                    1.0,
                    0.25,
                    0.0,
                    &[(0.0, "E"), (0.5, "1/2"), (1.0, "F")],
                    "FUEL",
                    vec![(0.0, 0.12, "#b03020")],
                ),
                l.fuel,
            );
            let bm = tri(0.0, 1.0, "BATT-GEN", 0.6);
            dial(c, 760.0, 70.0, 36.0, &bm);
            needle(c, 760.0, 70.0, 36.0, bm.map(bat_gen(l)), "#f0ede0", 0.82);
            lamp_dot(c, 745.0, 170.0, 11.0, l.running && l.air < 60.0, "#ff3020", "LOW AIR");
            lamp_dot(c, 790.0, 170.0, 9.0, l.lights, "#3070ff", "BEAM");
            toggle_sw(c, 60.0, 70.0, 13.0, l.lights, "LIGHTS");
            toggle_sw(c, 60.0, 160.0, 13.0, l.ignition, "ENGINE");
            c.set_fill_style(if l.starter { "#c03020" } else { "#7a2018" });
            c.begin_path();
            c.arc(110.0, 215.0, 14.0, 0.0, TAU);
            c.fill();
            c.set_fill_style("#c8c4b0");
            c.set_font(&format!("bold 10px {SANS}"));
            c.set_text_align("center");
            c.fill_text("START", 110.0, 243.0);
        }
        Panel::Civ(spec) => {
            let kmh = spec.id != "landrover";
            let cyr = spec.id == "lada";
            let top = if spec.vmax != 0.0 && !spec.vmax.is_nan() {
                (spec.vmax * 3.6 * (if kmh { 1.0 } else { MPH }) / 20.0).ceil() * 20.0 + if kmh { 20.0 } else { 10.0 }
            } else {
                160.0
            };
            let step = if kmh { 20.0 } else { 10.0 };
            let count = (top / step).floor() as usize + 1;
            let lbls: Vec<(f64, String)> = (0..count)
                .map(|i| i as f64 * step)
                .enumerate()
                .filter(|(i, _)| if kmh { true } else { i % 2 == 0 })
                .map(|(_, v)| (v, n(v)))
                .collect();
            let sm = DialO {
                v0: 0.0,
                v1: top,
                a0: -130.0,
                a1: 130.0,
                major: if kmh { 20.0 } else { 10.0 },
                minor: if kmh { 10.0 } else { 5.0 },
                labels: lbls,
                title: if kmh { if cyr { "км/ч" } else { "km/h" } } else { "MPH" },
                ty: Some(0.55),
                ls: 0.13,
                ..DialO::default()
            };
            dial(c, 200.0, 128.0, 112.0, &sm);
            odo(c, 200.0, 182.0, 96.0, 18.0, l.odo / (if kmh { 1000.0 } else { 1609.34 }));
            needle(c, 200.0, 128.0, 112.0, sm.map(l.kmh.abs() * (if kmh { 1.0 } else { MPH })), "#f4f0e0", 0.82);
            let g = |c: &mut Ctx2d, x, y, o, v| gauge(c, x, y, 58.0, o, 0.22, 0.55, v);
            g(
                c,
                470.0,
                80.0,
                DialO {
                    v0: 0.0,
                    v1: 1.0,
                    a0: -55.0,
                    a1: 55.0,
                    major: 0.5,
                    labels: lab(&[(0.0, if cyr { "0" } else { "E" }), (1.0, if cyr { "1" } else { "F" })]),
                    title: if cyr { "ТОПЛИВО" } else { "FUEL" },
                    bands: vec![(0.0, 0.12, "#b03020")],
                    ..DialO::default()
                },
                l.fuel,
            );
            g(
                c,
                470.0,
                196.0,
                DialO {
                    v0: 40.0,
                    v1: 120.0,
                    a0: -55.0,
                    a1: 55.0,
                    major: 40.0,
                    labels: lab(&[(40.0, if cyr { "40" } else { "C" }), (120.0, if cyr { "120" } else { "H" })]),
                    title: if spec.aircooled {
                        "OIL °C"
                    } else if cyr {
                        "ВОДА °C"
                    } else {
                        "TEMP"
                    },
                    bands: vec![(105.0, 120.0, "#c03020")],
                    ..DialO::default()
                },
                l.temp,
            );
            lamp_dot(c, 590.0, 60.0, 13.0, l.running && l.oil < 8.0 || !l.running && l.ignition, "#ff3020", "OIL");
            lamp_dot(c, 590.0, 140.0, 13.0, l.ignition && !l.generator, "#ff3020", "GEN");
            lamp_dot(c, 590.0, 215.0, 11.0, l.lights, "#30a040", "");
        }
    }
}

/// The background canvas as interior.js makes it: the panel colour, 260 strokes of paint wear (`Math.random`), then
/// `draw(bx, W, H, null, true, spec)`.
pub fn draw_background(c: &mut Ctx2d, panel: Panel, bg: &str, rnd: &mut dyn FnMut() -> f64) {
    let (w, h) = (c.width() as f64, c.height() as f64);
    c.set_fill_style(bg);
    c.fill_rect(0.0, 0.0, w, h);
    // a little paint wear on the panel
    for _ in 0..260 {
        let tone = if rnd() < 0.5 { "0,0,0" } else { "255,255,230" };
        let a = rnd() * 0.06;
        c.set_fill_style(&format!("rgba({tone},{})", n(a)));
        let (x, y, ww, hh) = (rnd() * w, rnd() * h, rnd() * 30.0, rnd() * 8.0);
        c.fill_rect(x, y, ww, hh);
    }
    draw_bg(c, panel, w, h);
}
