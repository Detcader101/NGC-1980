//! `game/js/interiors/bridgegear.js`'s canvas faces: the ALBATROSS's navigation bridge and Pri-Fly instruments as the
//! JS draws them (the period instruments' scales: `dial`, `needle`, `compass`, `eotDial`), the six live faces
//! `draw(u, S, t)` redraws at 4 Hz while somebody is up there, and the Pri-Fly status board (`drawBoard`, once).
//!
//! The faces' meshes, sizes and names are [`crate::shipgeo::create_bridge_live`]'s ([`crate::shipgeo::Face`]); what
//! they show is [`crate::shipgeo::BridgeLive::draw_canvas`], from the inputs of the last redraw ([`BridgeView`]).
//! Each function makes the JS's calls on a [`Ctx2d`] in the JS's order.

use ngc_canvas::Ctx2d;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use std::f64::consts::PI;

/// `deg`
pub const DEG: f64 = PI / 180.0;

/// The carrier unit as `draw(u, ...)` reads it: `u.yaw`, `u.speed` (m/s), `u.deckStatus` ('RED' / 'AMBER' /
/// 'GREEN', absent: GREEN).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BridgeUnit {
    pub yaw: f64,
    pub speed: f64,
    pub deck_status: Option<String>,
}

/// The sky carrier's helm state as `draw(..., S, ...)` reads it: the speed order `telV` and the helm `helmV`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HelmState {
    pub tel_v: f64,
    pub helm_v: f64,
}

/// What the live faces show: the inputs of the last `draw(u, S, t)` and the radar sweep at that moment (the
/// closure's `sweep`). The JS's first draw is `draw(null, null, 0)` with the sweep at 0: [`BridgeView::default`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BridgeView {
    pub u: Option<BridgeUnit>,
    pub s: Option<HelmState>,
    pub t: f64,
    pub sweep: f64,
}

/// `dial`'s options: `{ a0 = -135 deg, a1 = 135 deg, ticks = 10, minor = 2, labels = [], title = '', sub = '',
/// zones = [] }` (a zone: [from, to, colour], radians).
#[derive(Clone, Copy, Debug)]
pub struct Dial<'a> {
    pub a0: f64,
    pub a1: f64,
    pub ticks: i32,
    pub minor: i32,
    pub labels: &'a [&'a str],
    pub title: &'a str,
    pub sub: &'a str,
    pub zones: &'a [(f64, f64, &'a str)],
}

impl Default for Dial<'_> {
    fn default() -> Self {
        Dial { a0: -135.0 * DEG, a1: 135.0 * DEG, ticks: 10, minor: 2, labels: &[], title: "", sub: "", zones: &[] }
    }
}

const SANS: &str = "Liberation Sans, Arial, sans-serif";

/// `dial(x, cx, cy, r, o)`: a round instrument: bezel, black face, white scale from `a0` to `a1` (radians, 0 = up,
/// clockwise) with labels, a title and a subtitle.
pub fn dial(x: &mut Ctx2d, cx: f64, cy: f64, r: f64, o: &Dial) {
    x.save();
    x.translate(cx, cy);
    x.set_fill_style("#16181a");
    x.begin_path();
    x.arc(0.0, 0.0, r * 1.12, 0.0, 7.0);
    x.fill();
    x.set_stroke_style("#6a6f72");
    x.set_line_width(r * 0.06);
    x.stroke();
    x.set_fill_style("#060707");
    x.begin_path();
    x.arc(0.0, 0.0, r, 0.0, 7.0);
    x.fill();
    for &(b0, b1, c) in o.zones {
        x.set_stroke_style(c);
        x.set_line_width(r * 0.09);
        x.begin_path();
        x.arc(0.0, 0.0, r * 0.86, b0 - PI / 2.0, b1 - PI / 2.0);
        x.stroke();
    }
    x.set_stroke_style("#e8e6dc");
    x.set_fill_style("#e8e6dc");
    let n = o.ticks * o.minor;
    for i in 0..=n {
        let a = o.a0 + (o.a1 - o.a0) * i as f64 / n as f64;
        let big = i % o.minor == 0;
        x.set_line_width(r * if big { 0.035 } else { 0.02 });
        x.begin_path();
        let k = if big { 0.72 } else { 0.8 };
        x.move_to(m::sin(a) * r * k, -m::cos(a) * r * k);
        x.line_to(m::sin(a) * r * 0.92, -m::cos(a) * r * 0.92);
        x.stroke();
    }
    x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.2))));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    let nl = o.labels.len() as f64;
    for (i, t) in o.labels.iter().enumerate() {
        if t.is_empty() {
            continue;
        }
        let a = o.a0 + (o.a1 - o.a0) * i as f64 / (nl - 1.0);
        x.fill_text(t, m::sin(a) * r * 0.55, -m::cos(a) * r * 0.55);
    }
    x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.15))));
    x.fill_text(o.title, 0.0, r * 0.38);
    if !o.sub.is_empty() {
        x.set_font(&format!("{}px {SANS}", js_num_str(m::round(r * 0.12))));
        x.fill_text(o.sub, 0.0, r * 0.56);
    }
    x.restore();
}

/// `needle(x, cx, cy, r, a, c = '#f2f0e4', w = 0.06)`
#[allow(clippy::too_many_arguments)]
pub fn needle_full(x: &mut Ctx2d, cx: f64, cy: f64, r: f64, a: f64, c: &str, w: f64) {
    x.save();
    x.translate(cx, cy);
    x.rotate(a);
    x.set_fill_style(c);
    x.begin_path();
    x.move_to(-r * w, r * 0.12);
    x.line_to(0.0, -r * 0.88);
    x.line_to(r * w, r * 0.12);
    x.fill();
    x.set_fill_style("#333");
    x.begin_path();
    x.arc(0.0, 0.0, r * 0.08, 0.0, 7.0);
    x.fill();
    x.restore();
}

/// `needle(x, cx, cy, r, a)` with the defaults.
pub fn needle(x: &mut Ctx2d, cx: f64, cy: f64, r: f64, a: f64) {
    needle_full(x, cx, cy, r, a, "#f2f0e4", 0.06);
}

/// `compass(x, cx, cy, r, hdg, title = 'GYRO REPEATER')`: the gyro repeater's card (360 degrees, the lubber line at
/// the top); the card turns with the ship's head `hdg` (degrees).
pub fn compass(x: &mut Ctx2d, cx: f64, cy: f64, r: f64, hdg: f64, title: &str) {
    x.save();
    x.translate(cx, cy);
    x.set_fill_style("#1a1b1c");
    x.begin_path();
    x.arc(0.0, 0.0, r * 1.12, 0.0, 7.0);
    x.fill();
    x.set_fill_style("#d9d4c2");
    x.begin_path();
    x.arc(0.0, 0.0, r, 0.0, 7.0);
    x.fill();
    x.rotate(-hdg * DEG);
    x.set_stroke_style("#1a1a1a");
    x.set_fill_style("#1a1a1a");
    x.set_text_align("center");
    x.set_text_baseline("middle");
    let mut d = 0;
    while d < 360 {
        let big = d % 10 == 0;
        let df = d as f64;
        x.set_line_width(r * if big { 0.025 } else { 0.015 });
        x.begin_path();
        let k = if big { 0.8 } else { 0.86 };
        x.move_to(m::sin(df * DEG) * r * k, -m::cos(df * DEG) * r * k);
        x.line_to(m::sin(df * DEG) * r * 0.95, -m::cos(df * DEG) * r * 0.95);
        x.stroke();
        d += 5;
    }
    x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.14))));
    let mut d = 0;
    while d < 360 {
        x.save();
        x.rotate(d as f64 * DEG);
        let label = match d {
            0 => "N".to_string(),
            90 => "E".to_string(),
            180 => "S".to_string(),
            270 => "W".to_string(),
            _ => js_num_str(d as f64 / 10.0),
        };
        x.fill_text(&label, 0.0, -r * 0.66);
        x.restore();
        d += 30;
    }
    x.restore();
    x.save();
    x.translate(cx, cy);
    x.set_fill_style("#c0281c");
    x.begin_path();
    x.move_to(0.0, -r * 1.0);
    x.line_to(-r * 0.06, -r * 1.12);
    x.line_to(r * 0.06, -r * 1.12);
    x.fill(); // the lubber's mark
    x.set_fill_style("#e8e6dc");
    x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.16))));
    x.set_text_align("center");
    x.fill_text(title, 0.0, r * 1.32);
    x.restore();
}

/// `EOT`: the engine orders, ahead (top) .. back (bottom).
pub const EOT: [&str; 10] = ["FLANK", "FULL", "STD", "2/3", "1/3", "STOP", "1/3", "2/3", "FULL", "EMERG"];

/// `eotIndex(v)`: the order a speed order `v` shows.
pub fn eot_index(v: f64) -> usize {
    if v > 0.95 {
        0
    } else if v > 0.75 {
        1
    } else if v > 0.55 {
        2
    } else if v > 0.3 {
        3
    } else if v > 0.06 {
        4
    } else if v > -0.06 {
        5
    } else if v > -0.15 {
        6
    } else if v > -0.25 {
        7
    } else if v > -0.33 {
        8
    } else {
        9
    }
}

/// `eotDial(x, cx, cy, r, ord, shaft)`: the engine order indicator, ten sectors (AHEAD to the right of STOP, BACK
/// to the left) and the order pointer.
pub fn eot_dial(x: &mut Ctx2d, cx: f64, cy: f64, r: f64, ord: usize, shaft: i32) {
    let a0 = -150.0 * DEG;
    let a1 = 150.0 * DEG;
    let n = EOT.len();
    let seg = (a1 - a0) / n as f64;
    x.save();
    x.translate(cx, cy);
    x.set_fill_style("#16181a");
    x.begin_path();
    x.arc(0.0, 0.0, r * 1.1, 0.0, 7.0);
    x.fill();
    x.set_fill_style("#e6e2d2");
    x.begin_path();
    x.arc(0.0, 0.0, r, 0.0, 7.0);
    x.fill();
    for i in 0..n {
        let k = n - 1 - i;
        let a = a0 + seg * (i as f64 + 0.5); // EMERG back at the left .. FLANK ahead at the right
        x.set_fill_style(if k < 5 {
            "#1a1a1a"
        } else if k == 5 {
            "#7a1a12"
        } else {
            "#a8231b"
        });
        x.save();
        x.rotate(a);
        x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.14))));
        x.set_text_align("center");
        x.fill_text(EOT[k], 0.0, -r * 0.7);
        x.restore();
        x.set_stroke_style("#555");
        x.set_line_width(1.0);
        x.begin_path();
        x.move_to(0.0, 0.0);
        x.line_to(m::sin(a0 + seg * i as f64) * r, -m::cos(a0 + seg * i as f64) * r);
        x.stroke();
    }
    x.set_fill_style("#e6e2d2");
    x.begin_path();
    x.arc(0.0, 0.0, r * 0.45, 0.0, 7.0);
    x.fill();
    x.set_fill_style("#1a1a1a");
    x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(r * 0.16))));
    x.set_text_align("center");
    x.fill_text(&format!("NO. {shaft}"), 0.0, r * 0.12);
    let name = if shaft <= 2 {
        if shaft == 1 { "STBD OUTBD" } else { "STBD INBD" }
    } else if shaft == 3 {
        "PORT INBD"
    } else {
        "PORT OUTBD"
    };
    x.fill_text(name, 0.0, r * 0.32);
    x.restore();
    needle_full(x, cx, cy, r * 0.95, a0 + seg * ((n - 1) as f64 - ord as f64 + 0.5), "#c0281c", 0.05);
}

/// What `draw(u, S, t)` computes first: the ship's head (deg), the speed shown (kt), the speed order, the rudder,
/// the shaft rpm, the wind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Readings {
    pub hdg: f64,
    pub kt: f64,
    pub tel: f64,
    pub rud: f64,
    pub rpm: f64,
    pub wind: f64,
    pub wdir: f64,
}

/// `u.speed` as a JS condition (`u && u.speed`): there, non-zero and not NaN.
fn speed_of(u: Option<&BridgeUnit>) -> Option<f64> {
    u.map(|u| u.speed).filter(|s| *s != 0.0 && !s.is_nan())
}

/// The first lines of `draw(u, S, t)`.
pub fn readings(v: &BridgeView) -> Readings {
    let u = v.u.as_ref();
    let hdg = ((-(u.map_or(0.0, |u| u.yaw)) / DEG) % 360.0 + 360.0) % 360.0;
    let kt = speed_of(u).unwrap_or(0.0).abs() * 1.944 * 2.3; // the hull's 0.43 scale: show the speed she would make
    let tel = match v.s {
        Some(s) => s.tel_v,
        None => {
            if u.is_some_and(|u| u.speed > 0.5) {
                0.4
            } else {
                0.0
            }
        }
    };
    let rud = v.s.map_or(0.0, |s| s.helm_v);
    // Math.sign(tel || 1): 0 and NaN count as absent
    let sg = m::sign(if tel != 0.0 && !tel.is_nan() { tel } else { 1.0 });
    let rpm = m::max(0.0, m::min(1.0, tel.abs())) * 210.0 * sg;
    let wind = (if speed_of(u).is_some() { kt } else { 0.0 }) + 12.0;
    Readings { hdg, kt, tel, rud, rpm, wind, wdir: 0.0 }
}

/// `new Date(1980, 4, 12, 9 + Math.floor(t / 3600) % 12, Math.floor(t / 60) % 60, Math.floor(t) % 60)`'s
/// `getHours()` and `getMinutes()`: the Date takes the fields as local time and carries over (a negative `t` gives
/// negative fields: they borrow from the hour and the day). No daylight-saving change falls within a day of
/// 12 May 1980 in the zones the game is played in.
pub fn clock(t: f64) -> (f64, f64) {
    let h = 9.0 + (t / 3600.0).floor() % 12.0;
    let mi = (t / 60.0).floor() % 60.0;
    let s = t.floor() % 60.0;
    let total = h * 3600.0 + mi * 60.0 + s; // seconds from the day's midnight
    let hours = (total / 3600.0).floor().rem_euclid(24.0);
    let minutes = (total / 60.0).floor().rem_euclid(60.0);
    (hours, minutes)
}

const WIND_LABELS: [&str; 13] = ["0", "30", "60", "90", "120", "150", "180", "150", "120", "90", "60", "30", ""];
const SPEED_LABELS: [&str; 9] = ["0", "5", "10", "15", "20", "25", "30", "35", "40"];

/// The sill console (`sill`, 2024 x 176): WIND, SHIP'S SPEED (pit log), SHAFT RPM x 4, RUDDER ANGLE, GYRO
/// REPEATER, CLOCK, the alarm panel.
pub fn draw_sill(x: &mut Ctx2d, w: f64, h: f64, v: &BridgeView) {
    let rd = readings(v);
    let mm = w / 4.6;
    x.set_fill_style("#23292e");
    x.fill_rect(0.0, 0.0, w, h);
    let r = h * 0.36;
    let cy = h * 0.47;
    let at = |tx: f64| (tx + 2.3) * mm;
    let sub = format!("{} KT", js_num_str(m::round(rd.wind)));
    let o = Dial {
        a0: 0.0,
        a1: 2.0 * PI - 0.0001,
        ticks: 12,
        minor: 3,
        labels: &WIND_LABELS,
        title: "REL WIND",
        sub: &sub,
        ..Dial::default()
    };
    dial(x, at(-2.0), cy, r, &o);
    needle(x, at(-2.0), cy, r, rd.wdir);
    let o = Dial { ticks: 8, labels: &SPEED_LABELS, title: "SHIP'S SPEED", sub: "KNOTS", ..Dial::default() };
    dial(x, at(-1.45), cy, r, &o);
    needle(x, at(-1.45), cy, r, -135.0 * DEG + m::min(40.0, rd.kt) / 40.0 * 270.0 * DEG);
    let zones = [
        (-135.0 * DEG, -135.0 * DEG + 270.0 * DEG * 0.85, "#2a6a2a"),
        (-135.0 * DEG + 270.0 * DEG * 0.85, 135.0 * DEG, "#8a2a1a"),
    ];
    for i in 0..4 {
        let cx = at(-0.95 + i as f64 * 0.36);
        let rr = r * 0.78;
        let sub = format!("SHAFT {}", i + 1);
        let o = Dial {
            ticks: 5,
            labels: &["0", "50", "100", "150", "200", "250"],
            title: "RPM",
            sub: &sub,
            zones: &zones,
            ..Dial::default()
        };
        dial(x, cx, cy, rr, &o);
        needle(x, cx, cy, rr, -135.0 * DEG + rd.rpm.abs() / 250.0 * 270.0 * DEG);
    }
    let rud_zones = [(-90.0 * DEG, -2.0 * DEG, "#a8231b"), (2.0 * DEG, 90.0 * DEG, "#2a8a3a")];
    {
        let cx = at(0.75);
        let rr = r * 1.15;
        let o = Dial {
            a0: -90.0 * DEG,
            a1: 90.0 * DEG,
            ticks: 8,
            minor: 2,
            labels: &["40", "30", "20", "10", "0", "10", "20", "30", "40"],
            title: "RUDDER ANGLE",
            zones: &rud_zones,
            ..Dial::default()
        };
        dial(x, cx, cy, rr, &o);
        needle_full(x, cx, cy, rr, m::max(-1.0, m::min(1.0, rd.rud)) * 35.0 / 40.0 * 90.0 * DEG, "#f2e070", 0.06);
        x.set_fill_style("#e8e6dc");
        x.set_font(&format!("bold {}px Liberation Sans", js_num_str(m::round(r * 0.18))));
        x.set_text_align("center");
        x.fill_text("PORT", cx - rr * 0.55, cy + rr * 0.7);
        x.fill_text("STBD", cx + rr * 0.55, cy + rr * 0.7);
    }
    compass(x, at(1.45), cy, r * 0.95, rd.hdg, "GYRO REPEATER");
    {
        let cx = at(1.95);
        let (hours, minutes) = clock(v.t);
        let o = Dial {
            a0: 0.0,
            a1: 2.0 * PI,
            ticks: 12,
            minor: 5,
            labels: &["12", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", ""],
            title: "",
            ..Dial::default()
        };
        dial(x, cx, cy, r * 0.8, &o);
        needle(x, cx, cy, r * 0.55, (hours % 12.0 + minutes / 60.0) * 30.0 * DEG);
        needle(x, cx, cy, r * 0.8, minutes * 6.0 * DEG);
    }
    {
        let x0 = at(2.18);
        let lw = at(2.29) - x0;
        let alarm = (v.t % 2.0) < 1.0 && v.s.is_some_and(|s| s.helm_v.abs() > 0.9);
        for (i, col) in ["#2a6a2a", "#2a6a2a", "#5a1a12", "#5a1a12"].into_iter().enumerate() {
            x.set_fill_style(if i == 2 && alarm { "#ff4a2a" } else { col });
            x.begin_path();
            x.arc(x0 + lw / 2.0, h * (0.18 + i as f64 * 0.2), lw * 0.32, 0.0, 7.0);
            x.fill();
        }
    }
    x.set_fill_style("#c8c4b0");
    x.set_font(&format!("bold {}px Liberation Sans", js_num_str(m::round(h * 0.07))));
    x.set_text_align("center");
    x.fill_text("NAVIGATION BRIDGE  -  USS ALBATROSS  CV-44", w / 2.0, h * 0.95);
}

/// The steering stand's head (`helm`, 392 x 322): the ship's head on the gyro card and the rudder angle.
pub fn draw_helm(x: &mut Ctx2d, w: f64, h: f64, v: &BridgeView) {
    let rd = readings(v);
    x.set_fill_style("#23292e");
    x.fill_rect(0.0, 0.0, w, h);
    compass(x, w * 0.3, h * 0.45, h * 0.28, rd.hdg, "SHIP'S HEAD");
    let cx = w * 0.75;
    let cy = h * 0.52;
    let rr = h * 0.26;
    let rud_zones = [(-90.0 * DEG, -2.0 * DEG, "#a8231b"), (2.0 * DEG, 90.0 * DEG, "#2a8a3a")];
    let o = Dial {
        a0: -90.0 * DEG,
        a1: 90.0 * DEG,
        ticks: 4,
        minor: 2,
        labels: &["40", "20", "0", "20", "40"],
        title: "RUDDER",
        zones: &rud_zones,
        ..Dial::default()
    };
    dial(x, cx, cy, rr, &o);
    needle_full(x, cx, cy, rr, m::max(-1.0, m::min(1.0, rd.rud)) * 35.0 / 40.0 * 90.0 * DEG, "#f2e070", 0.06);
}

/// The lee helm's dial board (`eot`, 644 x 280): four engine order indicators showing the speed order.
pub fn draw_eot(x: &mut Ctx2d, w: f64, h: f64, v: &BridgeView) {
    let k = eot_index(readings(v).tel);
    x.set_fill_style("#2a3036");
    x.fill_rect(0.0, 0.0, w, h);
    for i in 0..4 {
        eot_dial(x, w * (0.14 + i as f64 * 0.24), h * 0.5, h * 0.4, k, 4 - i);
    }
}

/// A radar repeater's scope (`scope0` / `scope1`, 260 x 260, both alike): an SPA-25 PPI with its range rings, the
/// heading flash, the sweep at `v.sweep` and its fading trace, four contacts.
pub fn draw_scope(x: &mut Ctx2d, w: f64, v: &BridgeView) {
    let c = w / 2.0;
    x.set_fill_style("#020803");
    x.fill_rect(0.0, 0.0, w, w);
    x.set_stroke_style("rgba(80,220,110,0.35)");
    x.set_line_width(1.5);
    for i in 1..=4 {
        x.begin_path();
        x.arc(c, c, c * i as f64 / 4.3, 0.0, 7.0);
        x.stroke();
    }
    x.set_stroke_style("rgba(160,255,170,0.8)");
    x.begin_path();
    x.move_to(c, c);
    x.line_to(c, c - c * 0.95);
    x.stroke();
    for k in 0..24 {
        let a = v.sweep - k as f64 * 0.04;
        x.set_stroke_style(&format!("rgba(90,255,120,{})", js_num_str(0.5 * (1.0 - k as f64 / 24.0))));
        x.set_line_width(3.0);
        x.begin_path();
        x.move_to(c, c);
        x.line_to(c + m::sin(a) * c * 0.95, c - m::cos(a) * c * 0.95);
        x.stroke();
    }
    x.set_fill_style("rgba(140,255,150,0.7)");
    for [a, d] in [[0.6, 0.5], [2.3, 0.72], [4.1, 0.3], [5.2, 0.85]] {
        x.begin_path();
        x.arc(c + m::sin(a) * c * d, c - m::cos(a) * c * d, 3.0, 0.0, 7.0);
        x.fill();
    }
}

/// Pri-Fly's sill console (`prifly`, 1804 x 189): the DECK STATUS lights, wind over the deck, the BRC, ship speed,
/// the 5MC panel.
pub fn draw_prifly(x: &mut Ctx2d, w: f64, h: f64, v: &BridgeView) {
    let rd = readings(v);
    let mm = w / 4.1;
    let at = |tx: f64| (tx + 2.05) * mm;
    let r = h * 0.36;
    let cy = h * 0.48;
    x.set_fill_style("#26302a");
    x.fill_rect(0.0, 0.0, w, h);
    // (u && u.deckStatus) || 'GREEN'
    let st = v.u.as_ref().and_then(|u| u.deck_status.as_deref()).filter(|s| !s.is_empty()).unwrap_or("GREEN");
    for (i, (n, c)) in [("RED", "#ff3a22"), ("AMBER", "#ffb020"), ("GREEN", "#3aff5a")].into_iter().enumerate() {
        x.set_fill_style(if st == n { c } else { "#2a2a2a" });
        x.begin_path();
        x.arc(at(-1.75 + i as f64 * 0.25), cy - r * 0.2, r * 0.3, 0.0, 7.0);
        x.fill();
        x.set_fill_style("#d8d4c0");
        x.set_font(&format!("bold {}px Liberation Sans", js_num_str(m::round(r * 0.22))));
        x.set_text_align("center");
        x.fill_text(n, at(-1.75 + i as f64 * 0.25), cy + r * 0.45);
    }
    x.set_fill_style("#d8d4c0");
    x.fill_text("DECK STATUS", at(-1.5), h * 0.92);
    let sub = format!("{} KT", js_num_str(m::round(rd.wind)));
    let o = Dial {
        a0: 0.0,
        a1: 2.0 * PI - 0.0001,
        ticks: 12,
        minor: 3,
        labels: &WIND_LABELS,
        title: "WIND OVER DECK",
        sub: &sub,
        ..Dial::default()
    };
    dial(x, at(-0.6), cy, r, &o);
    needle(x, at(-0.6), cy, r, rd.wdir);
    compass(x, at(0.2), cy, r * 0.95, rd.hdg, "BRC");
    let o = Dial { ticks: 8, labels: &SPEED_LABELS, title: "SHIP SPEED", ..Dial::default() };
    dial(x, at(1.0), cy, r, &o);
    needle(x, at(1.0), cy, r, -135.0 * DEG + m::min(40.0, rd.kt) / 40.0 * 270.0 * DEG);
    x.set_fill_style("#1a1a1a");
    x.fill_rect(at(1.5), h * 0.15, at(1.95) - at(1.5), h * 0.6);
    x.set_fill_style("#c8c4b0");
    x.set_font(&format!("bold {}px Liberation Sans", js_num_str(m::round(r * 0.2))));
    x.fill_text("5MC FLT DECK", at(1.72), h * 0.3);
    x.fill_text("PRESS TO TALK", at(1.72), h * 0.5);
}

/// `drawBoard(f)`: the Pri-Fly status board (`board`, 988 x 494), grease pencil on a black board, a recovery in
/// progress (1980 air wing CVW-5's types). Drawn once.
pub fn draw_board(x: &mut Ctx2d, w: f64, h: f64) {
    x.set_fill_style("#121414");
    x.fill_rect(0.0, 0.0, w, h);
    x.set_stroke_style("#e8e8e0");
    x.set_line_width(2.0);
    let cols = ["SIDE", "TYPE", "PILOT", "FUEL", "LAUNCH", "RECOVER", "STATUS"];
    let cw = w / cols.len() as f64;
    let rh = h / 9.0;
    x.set_font(&format!("bold {}px {SANS}", js_num_str(m::round(rh * 0.5))));
    x.set_text_align("center");
    x.set_text_baseline("middle");
    x.set_fill_style("#f2d24a");
    for (i, c) in cols.iter().enumerate() {
        x.fill_text(c, cw * (i as f64 + 0.5), rh * 0.6);
    }
    for i in 1..cols.len() {
        x.begin_path();
        x.move_to(cw * i as f64, rh * 0.15);
        x.line_to(cw * i as f64, h - 4.0);
        x.stroke();
    }
    x.begin_path();
    x.move_to(0.0, rh * 1.15);
    x.line_to(w, rh * 1.15);
    x.stroke();
    let rows = [
        ["100", "F-4J", "SMITH", "5.2", "0915", "1045", "AIRBORNE"],
        ["104", "F-4J", "KOWALSKI", "4.8", "0915", "1045", "AIRBORNE"],
        ["300", "A-7E", "REYES", "6.1", "0930", "1100", "AIRBORNE"],
        ["501", "A-6E", "MILLER", "7.4", "0930", "1100", "TANKER"],
        ["601", "E-2B", "O'NEIL", "-", "0900", "1130", "STATION"],
        ["44", "UH-1H", "PLAYER", "-", "-", "-", "ON DECK"],
    ];
    x.set_font(&format!("{}px {SANS}", js_num_str(m::round(rh * 0.48))));
    x.set_fill_style("#ecece4");
    for (j, r) in rows.iter().enumerate() {
        for (i, c) in r.iter().enumerate() {
            x.fill_text(c, cw * (i as f64 + 0.5), rh * (1.8 + j as f64 * 1.05));
        }
    }
}
