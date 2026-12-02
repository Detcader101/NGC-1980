//! `game/js/units/air/tomcatcockpit.js`, the drawings: every canvas of both F-14A cockpits as the JS's calls on a
//! [`Ctx2d`] (crate `ngc-canvas`), compared with the JS on the recording canvas by
//! tools/golden/models/canvas-tomcatcockpit.mjs.
//!
//! Static (drawn at the build): `drawArt` (the pilot's panel art and side consoles), `drawRioArt` (the RIO's panel,
//! the DDD panel, the knee panel, armament and ECM panels, his consoles), every caption lamp's two faces, the AoA
//! indexer's six faces, the gauges' pre-rendered faces (`bg`). Redrawn by `update` (crate::tomcatupdate), each from
//! the [`Frame`] of the update that last redrew it: the HUD, VDI, HSD, TID and DDD, the gauges' moving parts, the
//! tapes and readouts, the caution panel, the RIO's CHAFF / FLARE window.

use crate::gaugekit::{
    D2R, DialFace, MONO, SANS, TAU, band, barber, dial_face, drum, face_bg, hub, lin, needle, needle_full, off_flag,
    p2, radial, txt, txt_full,
};
use crate::tomcatcockpit::{ADVS, CAUTS, MODES, TomcatCockpit, pilot_item, rio_item};
use crate::tomcatupdate::{FT, Frame, KT, LB, TomcatPanel, clamp, deg, units};
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::three::Vector3;
use std::f64::consts::PI;
use std::sync::Arc;

const GRN: &str = "#7dff8a";
/// `PH_`: the CRTs' phosphor
const BG: &str = "#020a04";
const FG: &str = "#7dff8a";
const DIM: &str = "#2f9a44";
const FAINT: &str = "#164a22";
const AMB: &str = "#ffd060";

/// `String(x).padStart(n, '0')`
fn pad(s: String, n: usize) -> String {
    let len = s.encode_utf16().count();
    if len >= n { s } else { format!("{}{}", "0".repeat(n - len), s) }
}
fn num(x: f64) -> String {
    js_num_str(x)
}
/// `ctext(c, t, x, y, s, col = PH_.fg, a = 'center')`
#[allow(clippy::too_many_arguments)]
fn ctext(c: &mut Ctx2d, t: &str, x: f64, y: f64, s: f64, col: &str, a: &str) {
    txt_full(c, t, x, y, col, s, a, MONO, true);
}
fn line(c: &mut Ctx2d, x0: f64, y0: f64, x1: f64, y1: f64) {
    c.begin_path();
    c.move_to(x0, y0);
    c.line_to(x1, y1);
    c.stroke();
}

// ------------------------------------------------------------------------------------------------ lamps

/// red, amber, green caption lamps: (on, off)
const RED: (&str, &str) = ("#ff2a14", "#3a0e08");
const AMBER: (&str, &str) = ("#ffaa18", "#2e2408");
const GREEN: (&str, &str) = ("#3cff50", "#0e2410");

/// Every caption lamp's text and colours (`lamp(parent, w, h, x, y, z, text, on, off)`; ink '#111' for all).
pub const LAMP_TEXT: [(&str, &str, (&str, &str)); 28] = [
    ("mc", "MASTER|CAUTION", AMBER),
    ("wheels", "WHEELS", RED),
    ("altlo", "ALT|LOW", RED),
    ("launch", "LAUNCH", RED),
    ("acm", "ACM", GREEN),
    ("sweep", "SWEEP", AMBER),
    ("hook", "HOOK", AMBER),
    ("fireL", "L FIRE", RED),
    ("fireR", "R FIRE", RED),
    ("rio.stt", "STT", AMBER),
    ("rio.tws", "TWS", GREEN),
    ("rio.rws", "RWS", GREEN),
    ("rio.pd", "PD", GREEN),
    ("rio.pulse", "PULSE", GREEN),
    ("rio.acm", "ACM", GREEN),
    ("threat.LAUNCH", "LAUNCH", RED),
    ("threat.SAM", "SAM", AMBER),
    ("threat.AAA", "AAA", AMBER),
    ("threat.AI", "AI", AMBER),
    ("threat.CW", "CW", AMBER),
    ("threat.MSL", "MSL", AMBER),
    ("rio.mc", "MASTER|CAUTION", AMBER),
    ("rio.ph", "PH", GREEN),
    ("rio.sp", "SP", GREEN),
    ("rio.sw", "SW", GREEN),
    ("idx.hi", "", ("#40ff50", "#222")),
    ("idx.on", "", ("#ffb020", "#222")),
    ("idx.lo", "", ("#ff3a20", "#222")),
];

/// `lamp(...)`'s `mk(litOn)`
fn draw_lamp(c: &mut Ctx2d, w: f64, h: f64, text: &str, (on, off): (&str, &str), lit: bool) {
    c.set_fill_style(if lit { on } else { off });
    c.fill_rect(0.0, 0.0, w, h);
    c.set_stroke_style("#000");
    c.set_line_width(4.0);
    c.stroke_rect(0.0, 0.0, w, h);
    let l: Vec<&str> = text.split('|').collect();
    let n = l.len() as f64;
    for (i, s) in l.iter().enumerate() {
        txt(
            c,
            s,
            w / 2.0,
            h / 2.0 + (i as f64 - (n - 1.0) / 2.0) * h * 0.4,
            if lit { "#111" } else { "#5c5650" },
            h * (if l.len() > 1 { 0.34 } else { 0.5 }),
        );
    }
}

/// the AoA indexer's faces: `chev(dn)` / `ring`, cleared first
fn draw_idx(c: &mut Ctx2d, key: &str, col: &str) {
    c.clear_rect(0.0, 0.0, 64.0, 64.0);
    if key == "idx.on" {
        c.set_stroke_style(col);
        c.set_line_width(9.0);
        c.begin_path();
        c.arc(32.0, 32.0, 20.0, 0.0, TAU);
        c.stroke();
    } else {
        c.set_stroke_style(col);
        c.set_line_width(10.0);
        c.begin_path();
        if key == "idx.hi" {
            c.move_to(8.0, 18.0);
            c.line_to(32.0, 46.0);
            c.line_to(56.0, 18.0);
        } else {
            c.move_to(8.0, 46.0);
            c.line_to(32.0, 18.0);
            c.line_to(56.0, 46.0);
        }
        c.stroke();
    }
}

// ------------------------------------------------------------------------------------------------ static panel art

/// `drawArt()`'s main panel (`art`, 1100 x 660: 1000 px a metre)
fn draw_panel_art(c: &mut Ctx2d) {
    let (pw, ph) = (1.1, 0.66);
    let px = |x: f64| (x + pw / 2.0) * 1000.0;
    let py = |y: f64| (ph / 2.0 - y) * 1000.0;
    c.set_fill_style("#353b40");
    c.fill_rect(0.0, 0.0, 1100.0, 660.0);
    let sect = |c: &mut Ctx2d, x0: f64, y0: f64, x1: f64, y1: f64| {
        c.set_fill_style("#3a4046");
        c.fill_rect(px(x0), py(y1), (x1 - x0) * 1000.0, (y1 - y0) * 1000.0);
        c.set_stroke_style("#22272b");
        c.set_line_width(3.0);
        c.stroke_rect(px(x0), py(y1), (x1 - x0) * 1000.0, (y1 - y0) * 1000.0);
        c.set_fill_style("#80868c");
        for [sx, sy] in
            [[x0 + 0.008, y0 + 0.008], [x1 - 0.008, y0 + 0.008], [x0 + 0.008, y1 - 0.008], [x1 - 0.008, y1 - 0.008]]
        {
            c.begin_path();
            c.arc(px(sx), py(sy), 3.0, 0.0, TAU);
            c.fill();
        }
    };
    sect(c, -0.335, 0.03, -0.125, 0.255);
    sect(c, 0.125, 0.03, 0.335, 0.255);
    sect(c, -0.118, 0.224, 0.118, 0.33);
    sect(c, -0.33, -0.215, -0.115, 0.03);
    sect(c, 0.115, -0.215, 0.33, 0.03);
    sect(c, -0.115, -0.25, 0.115, 0.03);
    c.set_fill_style("#e6e2cf");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    let lab = |c: &mut Ctx2d, t: &str, x: f64, y: f64, s: f64, col: &str| {
        c.set_fill_style(col);
        c.set_font(&format!("bold {}px {SANS}", num(s)));
        c.fill_text(t, px(x), py(y));
    };
    const L1: [(&str, &str); 20] = [
        ("VERTICAL VELOCITY", "VERT VEL"),
        ("AIRSPEED / MACH", "AIRSPEED/MACH"),
        ("ALTIMETER", "ALT"),
        ("RADAR ALTIMETER", "RADAR ALT"),
        ("STANDBY ATTITUDE", "STBY ATT"),
        ("WING SWEEP", "WING SWEEP"),
        ("ACCELEROMETER", "ACCEL"),
        ("BDHI", "BDHI"),
        ("CLOCK", "CLOCK"),
        ("NOZZLE POSITION", "NOZ L"),
        ("NOZZLE POSITION R", "NOZ R"),
        ("OIL PRESSURE", "OIL"),
        ("HYDRAULIC PRESSURE", "HYD"),
        ("RPM", "RPM"),
        ("TIT", "TIT"),
        ("FUEL FLOW", "FF"),
        ("ENGINE PRESSURE RATIO", "EPR"),
        ("LIQUID OXYGEN", "LOX"),
        ("CABIN PRESSURE ALTIMETER", "CABIN ALT"),
        ("ANGLE OF ATTACK", "AOA"),
    ];
    for (k, t) in L1 {
        let it = pilot_item(k);
        let hw = if it.h != 0.0 { it.h } else { it.w };
        lab(c, t, it.x, it.y - hw / 2.0 - 0.007, 7.0, "#e6e2cf");
    }
    lab(c, "MASTER ARM", -0.07, 0.228, 6.0, "#e6e2cf");
    lab(c, "WPN", 0.0, 0.232, 6.0, "#e6e2cf");
    lab(c, "JETT", 0.065, 0.232, 6.0, "#e6e2cf");
    lab(c, "F-14A", 0.0, 0.322, 8.0, "#cfd0c8");
    for (i, md) in MODES.iter().enumerate() {
        lab(c, md, -0.09 + i as f64 * 0.04, 0.307, 6.0, "#e6e2cf");
    }
    c.set_fill_style("#2a2e32");
    c.fill_rect(px(-0.545), py(-0.3), 120.0, 26.0);
    lab(c, "F-14A", -0.485, -0.315, 13.0, "#cfd0c8");
}

/// `consoleArt(cv, panels, labels)` and the knobs / switches drawn after it; the canvas is `scale(2, 2)` first (at
/// `canvasTex`), so the drawing is in 220 x 760 units
fn draw_console(c: &mut Ctx2d, left: bool) {
    c.scale(2.0, 2.0);
    let cx = |x: f64| (x + 0.1) / 0.2 * 220.0;
    let cy = |y: f64| (0.345 - y) / 0.69 * 760.0;
    type Lab = (&'static str, f64, f64, f64);
    let (panels, labels): (Vec<(f64, f64, &str)>, Vec<Lab>) = if left {
        (
            vec![(0.345, 0.2, ""), (0.2, -0.165, ""), (-0.165, -0.345, "AFCS")],
            vec![
                ("FLAPS", -0.05, 0.325, 12.0),
                ("UP", -0.08, 0.27, 11.0),
                ("DN", -0.08, 0.235, 11.0),
                ("FUEL", 0.05, 0.325, 12.0),
                ("DUMP", 0.05, 0.305, 10.0),
                ("OFF", 0.05, 0.235, 11.0),
                ("THROTTLES", 0.0, 0.185, 12.0),
                ("MAX", -0.075, 0.135, 9.0),
                ("MIL", -0.075, 0.082, 9.0),
                ("IDLE", -0.075, -0.11, 9.0),
                ("OFF", -0.075, -0.14, 9.0),
                ("L", -0.032, -0.155, 10.0),
                ("R", 0.026, -0.155, 10.0),
                ("PITCH", -0.07, -0.185, 9.0),
                ("ROLL", -0.035, -0.185, 9.0),
                ("YAW", 0.0, -0.185, 9.0),
                ("STAB AUG", -0.035, -0.248, 9.0),
                ("AUTOPILOT", -0.05, -0.322, 9.0),
                ("ALT", -0.005, -0.322, 9.0),
                ("VEC/PCD", 0.06, -0.215, 8.0),
                ("ACL", 0.06, -0.29, 8.0),
            ],
        )
    } else {
        (
            vec![
                (0.345, 0.225, "ELEC POWER"),
                (0.225, 0.105, "ENG START"),
                (0.105, -0.165, ""),
                (-0.165, -0.345, "ECS"),
            ],
            vec![
                ("L GEN", -0.055, 0.25, 9.0),
                ("R GEN", -0.015, 0.25, 9.0),
                ("EMERG", 0.045, 0.255, 9.0),
                ("NORM", -0.035, 0.315, 9.0),
                ("ENG CRANK", -0.02, 0.2, 10.0),
                ("L", -0.05, 0.135, 11.0),
                ("OFF", -0.02, 0.13, 9.0),
                ("R", 0.01, 0.135, 11.0),
                ("AIR", 0.06, 0.2, 9.0),
                ("SOURCE", 0.06, 0.188, 8.0),
                ("EXT LTS", -0.05, 0.085, 10.0),
                ("CANOPY", 0.04, 0.085, 10.0),
                ("OPEN", 0.04, -0.015, 9.0),
                ("PARK BRAKE", -0.02, -0.07, 10.0),
                ("CABIN TEMP", -0.04, -0.21, 9.0),
                ("OXYGEN", 0.04, -0.21, 9.0),
                ("ON", 0.04, -0.3, 9.0),
                ("RAM AIR", -0.04, -0.3, 9.0),
            ],
        )
    };
    c.set_fill_style("#2a2e32");
    c.fill_rect(0.0, 0.0, 220.0, 760.0);
    for (y1, y0, title) in panels {
        let (a, b) = (cy(y1), cy(y0));
        c.set_fill_style("#3a4046");
        c.fill_rect(6.0, a + 3.0, 208.0, b - a - 6.0);
        c.set_stroke_style("#1c2024");
        c.set_line_width(3.0);
        c.stroke_rect(6.0, a + 3.0, 208.0, b - a - 6.0);
        c.set_fill_style("#80868c");
        for [sx, sy] in [[13.0, a + 10.0], [207.0, a + 10.0], [13.0, b - 10.0], [207.0, b - 10.0]] {
            c.begin_path();
            c.arc(sx, sy, 3.0, 0.0, TAU);
            c.fill();
        }
        if !title.is_empty() {
            c.set_fill_style("#e6e2cf");
            c.set_font(&format!("bold 14px {SANS}"));
            c.set_text_align("center");
            c.set_text_baseline("middle");
            c.fill_text(title, 110.0, a + 16.0);
        }
    }
    for (t, lx, ly, s) in labels {
        c.set_fill_style("#e6e2cf");
        c.set_font(&format!("bold {}px {SANS}", num(s)));
        c.set_text_align("center");
        c.set_text_baseline("middle");
        c.fill_text(t, cx(lx), cy(ly));
    }
    if left {
        for kx in [0.06] {
            for ky in [-0.235, -0.31] {
                c.set_fill_style("#d6d6ce");
                c.fill_rect(cx(kx) - 7.0, cy(ky) - 5.0, 14.0, 10.0);
            }
        }
    } else {
        for [kx, ky] in [[-0.04, -0.255], [0.04, -0.255]] {
            c.set_fill_style("#16181a");
            c.begin_path();
            c.arc(cx(kx), cy(ky), 15.0, 0.0, TAU);
            c.fill();
            c.set_stroke_style("#6a7076");
            c.set_line_width(2.0);
            c.stroke();
            c.set_stroke_style("#e6e2cf");
            c.begin_path();
            c.move_to(cx(kx), cy(ky));
            c.line_to(cx(kx) + 8.0, cy(ky) - 10.0);
            c.stroke();
        }
    }
}

/// `drawRioArt`'s `sect(c, x0, y0, x1, y1, title, ts = 12)`
#[allow(clippy::too_many_arguments)]
fn rsect(c: &mut Ctx2d, x0: f64, y0: f64, x1: f64, y1: f64, title: &str, ts: f64) {
    c.set_fill_style("#3a4046");
    c.fill_rect(x0, y0, x1 - x0, y1 - y0);
    c.set_stroke_style("#1c2024");
    c.set_line_width(3.0);
    c.stroke_rect(x0, y0, x1 - x0, y1 - y0);
    c.set_fill_style("#80868c");
    for [sx, sy] in [[x0 + 8.0, y0 + 8.0], [x1 - 8.0, y0 + 8.0], [x0 + 8.0, y1 - 8.0], [x1 - 8.0, y1 - 8.0]] {
        c.begin_path();
        c.arc(sx, sy, 3.0, 0.0, TAU);
        c.fill();
    }
    if !title.is_empty() {
        c.set_fill_style("#e6e2cf");
        c.set_font(&format!("bold {}px {SANS}", num(ts)));
        c.set_text_align("center");
        c.set_text_baseline("middle");
        c.fill_text(title, (x0 + x1) / 2.0, y0 + 14.0);
    }
}
/// `lab(c, t, x, y, s = 9, col = '#e6e2cf')`
fn rlab(c: &mut Ctx2d, t: &str, x: f64, y: f64, s: f64, col: &str) {
    c.set_fill_style(col);
    c.set_font(&format!("bold {}px {SANS}", num(s)));
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text(t, x, y);
}
/// `knob(c, x, y, r = 10)`
fn knob(c: &mut Ctx2d, x: f64, y: f64, r: f64) {
    c.set_fill_style("#16181a");
    c.begin_path();
    c.arc(x, y, r, 0.0, TAU);
    c.fill();
    c.set_stroke_style("#6a7076");
    c.set_line_width(2.0);
    c.stroke();
    c.set_stroke_style("#e6e2cf");
    c.begin_path();
    c.move_to(x, y);
    c.line_to(x + r * 0.7, y - r * 0.6);
    c.stroke();
}
/// `win(c, x, y, w, h, t, s = 9)`
#[allow(clippy::too_many_arguments)]
fn win(c: &mut Ctx2d, x: f64, y: f64, w: f64, h: f64, t: &str, s: f64) {
    c.set_fill_style("#050505");
    c.fill_rect(x, y, w, h);
    rlab(c, t, x + w / 2.0, y + h / 2.0, s, "#ffb040");
}

/// the RIO's main face (`rart`, 1104 x 600: 1200 px a metre)
fn draw_rio_art(c: &mut Ctx2d) {
    let (rpw, rph, rpy) = (0.92, 0.5, 0.05);
    let px = |x: f64| (x + rpw / 2.0) * 1200.0;
    let py = |y: f64| (rpy + rph / 2.0 - y) * 1200.0;
    c.set_fill_style("#353b40");
    c.fill_rect(0.0, 0.0, 1104.0, 600.0);
    rsect(c, px(-0.44), py(0.265), px(-0.17), py(0.03), "", 12.0);
    rsect(c, px(0.17), py(0.265), px(0.445), py(0.03), "", 12.0);
    rsect(c, px(-0.16), py(0.2), px(0.16), py(-0.18), "", 12.0);
    const L: [(&str, &str); 12] = [
        ("STANDBY ATTITUDE", "STBY ATT"),
        ("UHF REMOTE", "UHF REMOTE"),
        ("AIRSPEED / MACH", "AIRSPEED/MACH"),
        ("ALTIMETER", "ALT"),
        ("CLOCK", "CLOCK"),
        ("FUEL TOTALIZER", "FUEL QTY"),
        ("THREAT LIGHTS", "THREAT"),
        ("BDHI", "BDHI"),
        ("CANOPY JETTISON", "CANOPY JETT"),
        ("TID", "TID"),
        ("NAV CONTROL / DATA READOUT", "NAV CONTROL"),
        ("TID CONTROL", "TID CONTROL"),
    ];
    for (k, t) in L {
        let it = rio_item(k);
        let hw = if it.h != 0.0 { it.h } else { it.w };
        rlab(c, t, px(it.x), py(it.y + hw / 2.0 + 0.008), 8.0, "#e6e2cf");
    }
    let u = rio_item("UHF PLACARD");
    c.set_fill_style("#1d2023");
    c.fill_rect(px(u.x - u.w / 2.0), py(u.y + u.h / 2.0), u.w * 1200.0, u.h * 1200.0);
    rlab(c, "UHF  AN/ARC-159", px(u.x), py(u.y), 8.0, "#e6e2cf");
    rlab(c, "AN/AWG-9", px(0.0), py(-0.19), 10.0, "#cfd0c8");
    rlab(c, "F-14A", px(0.44), py(0.28), 8.0, "#cfd0c8");
}

const RPX: f64 = 2016.0;
fn dd_x(px: f64) -> f64 {
    (px - 880.0) / RPX
}
fn dd_y(py: f64) -> f64 {
    (400.0 - py) / RPX
}

/// the DDD panel's art (`ddart`, 2400 px a metre)
fn draw_ddd_art(c: &mut Ctx2d, w: f64, h: f64) {
    let ddp = rio_item("DDD PANEL");
    let px = |x: f64| (x + ddp.w / 2.0) * 2400.0;
    let py = |y: f64| (ddp.h / 2.0 - y) * 2400.0;
    c.set_fill_style("#2a2e32");
    c.fill_rect(0.0, 0.0, w, h);
    rsect(c, px(-0.235), py(0.088), px(-0.06), py(-0.088), "RADAR", 12.0);
    rsect(c, px(-0.055), py(0.088), px(0.08), py(-0.088), "DDD", 12.0);
    rsect(c, px(0.085), py(0.088), px(0.235), py(-0.088), "AWG-9", 12.0);
    for (x, y, t) in [
        (455.0, 265.0, "ELEV"),
        (513.0, 265.0, "AZ"),
        (475.0, 378.0, "GAIN"),
        (555.0, 378.0, "RANGE"),
        (520.0, 448.0, "VIDEO"),
        (755.0, 340.0, "BRT"),
        (735.0, 545.0, "ASPECT"),
        (1035.0, 340.0, "PRF"),
        (1035.0, 465.0, "PD/PULSE"),
        (1025.0, 545.0, "MLC"),
    ] {
        rlab(c, t, px(dd_x(x)), py(dd_y(y) + 0.016), 8.0, "#e6e2cf");
    }
    for (x, y, t) in [
        (585.0, 260.0, "XMIT"),
        (658.0, 260.0, "STBY"),
        (1105.0, 265.0, "IFF"),
        (1170.0, 265.0, "VC"),
        (1140.0, 375.0, "JAM"),
    ] {
        rlab(c, t, px(dd_x(x)), py(dd_y(y) + 0.018), 8.0, "#e6e2cf");
    }
    for (x, t) in [(1150.0, "TGT"), (1190.0, "SZ"), (1230.0, "ALT")] {
        win(c, px(dd_x(x)) - 16.0, py(dd_y(500.0)) - 9.0, 32.0, 18.0, "00", 8.0);
        rlab(c, t, px(dd_x(x)), py(dd_y(500.0)) - 16.0, 7.0, "#e6e2cf");
    }
}

type PanelItem = (&'static str, f64, f64, f64);
/// `panel(t, title, items, knobs)`: the knee panel, the armament and ECM panels
fn draw_rio_panel(c: &mut Ctx2d, w: f64, h: f64, title: &str, items: &[PanelItem], knobs: &[[f64; 3]]) {
    c.set_fill_style("#2a2e32");
    c.fill_rect(0.0, 0.0, w, h);
    rsect(c, 4.0, 4.0, w - 4.0, h - 4.0, title, 11.0);
    for &(tx, u, v, s) in items {
        rlab(c, tx, w * u, h * v, s, "#e6e2cf");
    }
    for &[u, v, r] in knobs {
        knob(c, w * u, h * v, r);
    }
}

const RCON_L_ITEMS: [(&str, &str, f64, f64); 10] = [
    ("10 EJECT CMD", "out", 0.00, 0.08),
    ("9 RADAR IR/TV", "out", 0.08, 0.30),
    ("8 COMPUTER ADDRESS", "in", 0.00, 0.30),
    ("7 LIQ COOLING", "out", 0.30, 0.40),
    ("6 TACAN", "out", 0.40, 0.52),
    ("5 INTEGRATED CONTROL", "in", 0.30, 0.66),
    ("4 ICS", "out", 0.52, 0.62),
    ("3 COMM/NAV CMD", "out", 0.62, 0.74),
    ("2 OXYGEN", "both", 0.74, 0.87),
    ("1 G VALVE", "both", 0.87, 1.00),
];
const RCON_R_ITEMS: [(&str, &str, f64, f64); 13] = [
    ("30 ECM DISPLAY CTL", "out", 0.00, 0.12),
    ("29 DDI", "in", 0.00, 0.12),
    ("32 ECM CONTROL", "out", 0.12, 0.26),
    ("31 DATA LINK / INT LT", "in", 0.12, 0.26),
    ("33 DECM", "out", 0.26, 0.36),
    ("35 IFF TRANSPONDER", "in", 0.26, 0.48),
    ("36 CHAFF / FLARE", "out", 0.36, 0.48),
    ("38 ALE-29A PROGRAMMER", "out", 0.48, 0.62),
    ("37 AA1 CONTROL", "in", 0.48, 0.62),
    ("39 IFF ANT TEST", "in", 0.62, 0.70),
    ("40 RADAR BEACON", "in", 0.70, 0.78),
    ("41 KY-28", "out", 0.70, 0.86),
    ("42 ELEC PWR TEST", "in", 0.78, 1.00),
];
/// `WINS`: the readout windows by item number
fn wins(num: &str) -> Option<&'static str> {
    match num {
        "6" => Some("CH 071X"),
        "29" => Some("00.0"),
        "35" => Some("3 / 7700"),
        "3" => Some("243.00"),
        "31" => Some("ADR 012"),
        _ => None,
    }
}

/// the RIO's side consoles (`rcon`, 220 x 660): fig. 1-4's key diagram; returns `cmWin` (the CHAFF / FLARE window)
fn draw_rio_console(c: &mut Ctx2d, s: f64, w: f64, h: f64) -> Option<[f64; 4]> {
    let items: &[(&str, &str, f64, f64)] = if s < 0.0 { &RCON_L_ITEMS } else { &RCON_R_ITEMS };
    let mut cm_win = None;
    c.set_fill_style("#30353a");
    c.fill_rect(0.0, 0.0, w, h);
    for &(name, col, f0, f1) in items {
        if col == "edge" {
            continue;
        }
        let out = if s < 0.0 { [2.0, w / 2.0 - 2.0] } else { [w / 2.0 + 2.0, w - 2.0] };
        let inn = if s < 0.0 { [w / 2.0 + 2.0, w - 2.0] } else { [2.0, w / 2.0 - 2.0] };
        let [x0, x1] = if col == "both" {
            [2.0, w - 2.0]
        } else if col == "out" {
            out
        } else {
            inn
        };
        let (y0, y1) = (f0 * h + 2.0, f1 * h - 2.0);
        let num = name.split(' ').next().unwrap();
        let legend = &name[num.len() + 1..];
        let (ww, hh) = (x1 - x0, y1 - y0);
        rsect(c, x0, y0, x1, y1, legend, if legend.encode_utf16().count() > 12 { 8.0 } else { 9.0 });
        rlab(c, num, x0 + 10.0, y1 - 9.0, 7.0, "#9aa0a6");
        if let Some(t) = wins(num) {
            win(c, x0 + 8.0, y0 + 24.0, ww - 16.0, 16.0, t, 9.0);
        }
        if num == "36" {
            let cw = [x0 + 8.0, y0 + 24.0, ww - 16.0, 16.0];
            cm_win = Some(cw);
            win(c, cw[0], cw[1], cw[2], cw[3], "", 9.0);
        }
        if hh > 44.0 {
            let ky = y0 + hh * (if wins(num).is_some() || num == "36" { 0.72 } else { 0.6 });
            knob(c, x0 + ww * 0.28, ky, m::min(9.0, hh * 0.14));
            knob(c, x1 - ww * 0.28, ky, m::min(9.0, hh * 0.14));
        }
    }
    cm_win
}

/// the CHAFF / FLARE counters drawn over the right console's window (`update`, ngc/look-sams)
fn draw_cm_window(c: &mut Ctx2d, w: [f64; 4], cm: [f64; 2]) {
    c.set_fill_style("#050505");
    c.fill_rect(w[0], w[1], w[2], w[3]);
    c.set_fill_style("#ffb040");
    c.set_font(&format!("bold {}px {MONO}", num(w[3] * 0.7)));
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.fill_text(&format!("F {}   C {}", pad(num(cm[0]), 2), pad(num(cm[1]), 2)), w[0] + w[2] / 2.0, w[1] + w[3] / 2.0);
}

// ------------------------------------------------------------------------------------------------ gauges

/// `asiMap(v)`: expanded 100-400 kt
fn asi_map(v: f64) -> f64 {
    if v <= 100.0 {
        v / 100.0 * 30.0
    } else if v <= 400.0 {
        30.0 + (v - 100.0) / 300.0 * 180.0
    } else {
        210.0 + m::min(v - 400.0, 450.0) / 450.0 * 120.0
    }
}
/// `vsiMap(v)`: +-6000 ft/min, expanded near zero
fn vsi_map(v: f64) -> f64 {
    let s = m::sign(v);
    let a = m::min(6000.0, v.abs());
    -90.0
        + s * (if a <= 1000.0 {
            a / 1000.0 * 70.0
        } else if a <= 2000.0 {
            70.0 + (a - 1000.0) / 1000.0 * 40.0
        } else {
            110.0 + (a - 2000.0) / 4000.0 * 60.0
        })
}
fn sw_map(v: f64) -> f64 {
    lin(20.0, -120.0, 75.0, 140.0, v)
}
fn g_map(v: f64) -> f64 {
    lin(-4.0, -150.0, 10.0, 150.0, v)
}
fn noz_map(v: f64) -> f64 {
    lin(0.0, -120.0, 100.0, 120.0, v)
}
fn oil_map(v: f64) -> f64 {
    lin(0.0, -135.0, 100.0, 135.0, v)
}

fn face<'a>(map: &'a dyn Fn(f64) -> f64, v0: f64, v1: f64, major: f64, minor: f64) -> DialFace<'a> {
    DialFace {
        map,
        v0,
        v1,
        minor,
        major,
        bands: &[],
        reds: &[],
        labels: &[],
        lr: None,
        ls: None,
        title: None,
        ty: None,
        ts: None,
    }
}

/// a gauge's pre-rendered face (`gauge(key, size, face, ...)`'s `bg`); `false` for the faceless (adi, rwr, radi, rrwr)
fn draw_face(c: &mut Ctx2d, key: &str, w: f64) -> bool {
    let r = w / 2.0;
    match key {
        "asi" => {
            face_bg(c, w, "#0c0d0e");
            let mut v = 0.0;
            while v <= 850.0 {
                let maj = v % 50.0 == 0.0;
                if !(v > 400.0 && v % 50.0 != 0.0) {
                    radial(
                        c,
                        r,
                        asi_map(v),
                        "#ecebe2",
                        r * (if maj { 0.74 } else { 0.84 }),
                        r * 0.93,
                        if maj { r * 0.04 } else { r * 0.02 },
                    );
                }
                v += 10.0;
            }
            for v in [100.0, 150.0, 200.0, 250.0, 300.0, 350.0, 400.0, 500.0, 600.0, 700.0, 800.0] {
                let [x, y] = p2(r, r * 0.58, asi_map(v));
                txt(c, &num(v / 10.0), x, y, "#ecebe2", r * 0.15);
            }
            txt(c, "KNOTS", r, r * 1.36, "#cfcdc0", r * 0.1);
            c.set_fill_style("#000");
            c.fill_rect(r * 0.62, r * 1.12, r * 0.76, r * 0.26);
        }
        "sweep" => {
            face_bg(c, w, "#0c0d0e");
            let mut v = 20.0;
            while v <= 68.0 {
                radial(c, r, sw_map(v), "#ecebe2", r * (if v % 8.0 == 4.0 { 0.8 } else { 0.72 }), r * 0.93, r * 0.035);
                v += 4.0;
            }
            for v in [20.0, 28.0, 36.0, 44.0, 52.0, 60.0, 68.0] {
                let [x, y] = p2(r, r * 0.56, sw_map(v));
                txt(c, &num(v), x, y, "#ecebe2", r * 0.15);
            }
            band(c, r, sw_map(68.5), sw_map(75.0), "#d8d0b0", r * 0.86, r * 0.1);
            let [ox, oy] = p2(r, r * 0.56, sw_map(74.0));
            txt(c, "OV", ox, oy, "#ecebe2", r * 0.14);
            txt(c, "SWEEP", r, r * 1.42, "#cfcdc0", r * 0.1);
        }
        "gmeter" => {
            let labels: Vec<(f64, String)> =
                [-4.0, -2.0, 0.0, 2.0, 4.0, 6.0, 8.0, 10.0].iter().map(|&v| (v, num(v))).collect();
            let lr: Vec<(f64, &str)> = labels.iter().map(|(v, t)| (*v, t.as_str())).collect();
            let mut o = face(&g_map, -4.0, 10.0, 2.0, 1.0);
            o.labels = &lr;
            o.reds = &[-3.0, 7.5];
            o.title = Some("G");
            o.ty = Some(1.3);
            dial_face(c, w, &o);
        }
        "flap" => {
            face_bg(c, w, "#0c0d0e");
            txt(c, "SLAT", r * 0.6, r * 0.32, "#cfcdc0", r * 0.15);
            txt(c, "FLAP", r * 1.4, r * 0.32, "#cfcdc0", r * 0.15);
            for x in [0.6, 1.4] {
                c.set_stroke_style("#ecebe2");
                c.set_line_width(2.0);
                c.stroke_rect(r * x - r * 0.13, r * 0.48, r * 0.26, r * 1.0);
                for k in 0..=4 {
                    let y = r * 0.48 + k as f64 * r * 0.25;
                    c.begin_path();
                    c.move_to(r * x + r * 0.15, y);
                    c.line_to(r * x + r * 0.24, y);
                    c.stroke();
                }
            }
            txt(c, "UP", r, r * 0.52, "#ecebe2", r * 0.12);
            txt(c, "DN", r, r * 1.44, "#ecebe2", r * 0.12);
        }
        "alt" | "ralt2" => {
            let ks: &[f64] = if key == "alt" {
                &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0]
            } else {
                &[0.0, 2.0, 4.0, 6.0, 8.0]
            };
            let labels: Vec<(f64, String)> = ks.iter().map(|&k| (k * 100.0, num(k))).collect();
            let lr: Vec<(f64, &str)> = labels.iter().map(|(v, t)| (*v, t.as_str())).collect();
            let map = |v: f64| lin(0.0, 0.0, 1000.0, 360.0, v);
            let mut o = face(&map, 0.0, 980.0, 100.0, 20.0);
            o.labels = &lr;
            o.lr = Some(0.6);
            dial_face(c, w, &o);
        }
        "vsi" => {
            face_bg(c, w, "#0c0d0e");
            for v in [-6000.0, -4000.0, -2000.0, -1000.0, -500.0, 0.0, 500.0, 1000.0, 2000.0, 4000.0, 6000.0] {
                radial(c, r, vsi_map(v), "#ecebe2", r * 0.74, r * 0.93, r * 0.04);
            }
            for (v, t) in [
                (0.0, "0"),
                (1000.0, "1"),
                (2000.0, "2"),
                (4000.0, "4"),
                (6000.0, "6"),
                (-1000.0, "1"),
                (-2000.0, "2"),
                (-4000.0, "4"),
            ] {
                let [x, y] = p2(r, r * 0.58, vsi_map(v));
                txt(c, t, x, y, "#ecebe2", r * 0.17);
            }
            txt(c, "UP", r * 1.0, r * 0.62, "#cfcdc0", r * 0.1);
            txt(c, "DN", r * 1.0, r * 1.38, "#cfcdc0", r * 0.1);
            txt(c, "x1000", r * 1.35, r, "#cfcdc0", r * 0.1);
        }
        "clock" | "rclk" => {
            let map = |v: f64| lin(0.0, 0.0, 60.0, 360.0, v);
            let (minor, labels, ls): (f64, &[(f64, &str)], f64) = if key == "clock" {
                (1.0, &[(0.0, "12"), (15.0, "3"), (30.0, "6"), (45.0, "9")], 0.22)
            } else {
                (5.0, &[(0.0, "12"), (30.0, "6")], 0.24)
            };
            let mut o = face(&map, 0.0, 59.0, 5.0, minor);
            o.labels = labels;
            o.ls = Some(ls);
            dial_face(c, w, &o);
        }
        "nozL" | "nozR" => {
            let mut o = face(&noz_map, 0.0, 100.0, 25.0, 12.5);
            o.labels = &[(0.0, "C"), (50.0, "1/2"), (100.0, "O")];
            o.ls = Some(0.2);
            dial_face(c, w, &o);
        }
        "hyd" | "lox" | "cabin" => {
            let map = |v: f64| lin(0.0, -135.0, 100.0, 135.0, v);
            let labels: &[(f64, &str)] = match key {
                "hyd" => &[(0.0, "0"), (50.0, "1.5"), (100.0, "3")],
                "lox" => &[(0.0, "0"), (50.0, "5"), (100.0, "10")],
                _ => &[(0.0, "0"), (50.0, "25"), (100.0, "50")],
            };
            let mut o = face(&map, 0.0, 100.0, 25.0, 12.5);
            o.labels = labels;
            o.ls = Some(0.2);
            dial_face(c, w, &o);
        }
        "ralt" => {
            let map = |v: f64| lin(0.0, -150.0, 5000.0, 150.0, v);
            let mut o = face(&map, 0.0, 5000.0, 1000.0, 500.0);
            o.labels = &[(0.0, "0"), (1000.0, "1"), (2000.0, "2"), (3000.0, "3"), (4000.0, "4"), (5000.0, "5")];
            o.ls = Some(0.2);
            dial_face(c, w, &o);
        }
        "bdhi" | "rbdhi" => {
            face_bg(c, w, "#0c0d0e");
            let mut a = 0.0;
            while a < 360.0 {
                radial(c, r, a, "#cfcdc0", r * (if a % 30.0 != 0.0 { 0.86 } else { 0.8 }), r * 0.92, 2.0);
                a += 10.0;
            }
            for (t, a) in [("N", 0.0), ("E", 90.0), ("S", 180.0), ("W", 270.0)] {
                let [x, y] = p2(r, r * 0.68, a);
                txt(c, t, x, y, "#f2f2ea", r * 0.14);
            }
        }
        "oil" => {
            let mut o = face(&oil_map, 0.0, 100.0, 25.0, 12.5);
            o.bands = &[(25.0, 65.0, "#2db040")];
            o.labels = &[(0.0, "0"), (50.0, "50"), (100.0, "100")];
            o.ls = Some(0.2);
            dial_face(c, w, &o);
        }
        "rasi" => {
            face_bg(c, w, "#0c0d0e");
            let mut v = 0.0;
            while v <= 850.0 {
                radial(c, r, asi_map(v), "#ecebe2", r * 0.76, r * 0.93, r * 0.035);
                v += 50.0;
            }
            for v in [100.0, 200.0, 300.0, 400.0, 600.0, 800.0] {
                let [x, y] = p2(r, r * 0.58, asi_map(v));
                txt(c, &num(v / 10.0), x, y, "#ecebe2", r * 0.16);
            }
            txt(c, "KNOTS", r, r * 1.36, "#cfcdc0", r * 0.1);
        }
        _ => return false,
    }
    true
}

/// `flaky(S, i)`: the failing avionics' flicker
fn flaky(s: &TomcatPanel, i: usize, now: f64) -> bool {
    s.avionics < 0.4 && (now / 700.0 + i as f64 * 1.7) % 3.0 < 1.2
}

/// `adiDyn`: the standby attitude indicator (no face: drawn whole)
fn adi_dyn(c: &mut Ctx2d, w: f64, f: &Frame) {
    let r = w / 2.0;
    c.clear_rect(0.0, 0.0, w, w);
    if f.s.stby_off {
        face_bg(c, w, "#0c0d0e");
        off_flag(c, w, "OFF", 0.3, 0.62, -0.35);
        return;
    }
    let ppd = r * 0.024;
    c.save();
    c.begin_path();
    c.arc(r, r, r * 0.97, 0.0, TAU);
    c.clip();
    c.translate(r, r);
    c.rotate(-f.v.r);
    let off = clamp(f.v.p / D2R, -60.0, 60.0) * ppd;
    c.set_fill_style("#5a8cc0");
    c.fill_rect(-w, -2.0 * w + off, 2.0 * w, 2.0 * w);
    c.set_fill_style("#2a2a2a");
    c.fill_rect(-w, off, 2.0 * w, 2.0 * w);
    c.set_stroke_style("#fff");
    c.set_line_width(r * 0.03);
    c.begin_path();
    c.move_to(-w, off);
    c.line_to(w, off);
    c.stroke();
    c.set_line_width(r * 0.018);
    let mut p = -30.0;
    while p <= 30.0 {
        if p != 0.0 {
            let y = off - p * ppd;
            let ww = r * 0.24;
            c.begin_path();
            c.move_to(-ww, y);
            c.line_to(ww, y);
            c.stroke();
        }
        p += 10.0;
    }
    c.restore();
    c.set_fill_style("#111");
    c.begin_path();
    c.arc(r, r, r, 0.0, TAU);
    c.arc_ccw(r, r, r * 0.82, 0.0, TAU, true);
    c.fill();
    for a in [-60.0, -30.0, 30.0, 60.0] {
        radial(c, r, a, "#ecebe2", r * 0.82, r * 0.96, r * 0.03);
    }
    c.set_stroke_style("#ff9a20");
    c.set_line_width(r * 0.07);
    c.begin_path();
    c.move_to(r * 0.45, r);
    c.line_to(r * 0.8, r);
    c.line_to(r * 0.9, r * 1.1);
    c.move_to(r * 1.55, r);
    c.line_to(r * 1.2, r);
    c.line_to(r * 1.1, r * 1.1);
    c.stroke();
}

/// `rwrDraw`: the ALR-45 azimuth scope (the pilot's and the RIO's repeat)
fn rwr_draw(c: &mut Ctx2d, w: f64, f: &Frame) {
    let r = w / 2.0;
    c.set_fill_style("#020803");
    c.begin_path();
    c.arc(r, r, r, 0.0, TAU);
    c.fill();
    c.set_stroke_style("#1f7a2c");
    c.set_line_width(2.0);
    for rr in [0.33, 0.66, 0.95] {
        c.begin_path();
        c.arc(r, r, r * rr, 0.0, TAU);
        c.stroke();
    }
    let mut a = 0.0;
    while a < 360.0 {
        radial(c, r, a, "#1f7a2c", r * 0.9, r * 0.97, 2.0);
        a += 30.0;
    }
    if !f.s.power {
        return;
    }
    for t in &f.s.rwr {
        let [x, y] = p2(r, r * clamp(0.25 + 0.7 * t.r, 0.2, 0.92), t.brg * 180.0 / PI);
        let col = if t.launch { "#ff6a40" } else { "#7dff8a" };
        let blink = !t.launch || f.now % 300.0 < 180.0;
        if !blink {
            continue;
        }
        txt_full(c, &t.sym, x, y, col, r * 0.2, "center", MONO, true);
        if t.lock || t.launch {
            c.set_stroke_style(col);
            c.set_line_width(2.0);
            c.begin_path();
            c.arc(x, y, r * 0.14, 0.0, TAU);
            c.stroke();
        }
    }
    c.set_fill_style("#7dff8a");
    c.begin_path();
    c.move_to(r, r - 6.0);
    c.line_to(r - 5.0, r + 5.0);
    c.line_to(r + 5.0, r + 5.0);
    c.fill();
}

/// a gauge's moving part (`G.dyn(c, W, S, G)`), drawn after the face
fn draw_dyn(c: &mut Ctx2d, key: &str, i: usize, w: f64, f: &Frame) {
    let r = w / 2.0;
    let (s, v) = (&f.s, &f.v);
    match key {
        "asi" => {
            if flaky(s, i, f.now) {
                off_flag(c, w, "OFF", 0.3, 0.62, -0.35);
                return;
            }
            txt_full(c, &to_fixed(v.mach, 2), r, r * 1.25, "#f2f2ea", r * 0.2, "center", MONO, true);
            txt(c, "MACH", r, r * 0.7, "#cfcdc0", r * 0.1);
            needle(c, r, asi_map(v.ias), r * 0.86);
            hub(c, r, 0.1);
        }
        "sweep" => {
            let sw = &s.sweep;
            c.set_fill_style("#000");
            c.fill_rect(r * 0.58, r * 1.12, r * 0.84, r * 0.24);
            let mode = if sw.mode.is_empty() { "AUTO".to_string() } else { sw.mode.to_uppercase() };
            let col = if sw.mode == "EMER" || sw.mode == "OVER" {
                "#ff6040"
            } else if sw.mode == "MAN" {
                "#ffd060"
            } else {
                "#f2f2ea"
            };
            txt(c, &mode, r, r * 1.24, col, r * 0.16);
            let [bx, by] = p2(r, r * 0.93, sw_map(v.cmd));
            c.set_fill_style("#ff9a20");
            c.begin_path();
            c.arc(bx, by, r * 0.08, 0.0, TAU);
            c.fill();
            txt(c, "C", bx, by, "#111", r * 0.11);
            needle(c, r, sw_map(v.sweep), r * 0.84);
            hub(c, r, 0.1);
        }
        "gmeter" => {
            needle_full(c, r, g_map(s.gmax.unwrap_or(1.0)), r * 0.8, "#d0a040", r * 0.05, 0.1, r, r);
            needle_full(c, r, g_map(s.gmin.unwrap_or(1.0)), r * 0.8, "#d0a040", r * 0.05, 0.1, r, r);
            needle(c, r, g_map(v.g), r * 0.86);
            hub(c, r, 0.1);
        }
        "flap" => {
            c.set_fill_style("#f2f2ea");
            c.fill_rect(r * 0.49, r * 0.5, r * 0.22, r * 0.96 * v.slat + 2.0);
            c.fill_rect(r * 1.29, r * 0.5, r * 0.22, r * 0.96 * v.flap + 2.0);
        }
        "alt" => {
            if flaky(s, i, f.now) {
                off_flag(c, w, "OFF", 0.3, 0.62, -0.35);
                return;
            }
            drum(
                c,
                r * 0.5,
                r * 0.72,
                r * 1.0,
                r * 0.28,
                f64::floor(m::max(0.0, v.alt) / 100.0),
                3,
                "#f2f2ea",
                "#050505",
            );
            txt(c, "FT", r, r * 1.3, "#cfcdc0", r * 0.1);
            needle(c, r, (m::max(0.0, v.alt) % 1000.0) / 1000.0 * 360.0, r * 0.86);
            hub(c, r, 0.1);
        }
        "vsi" => {
            needle(c, r, vsi_map(v.vsi), r * 0.86);
            hub(c, r, 0.1);
        }
        "adi" | "radi" => adi_dyn(c, w, f),
        "clock" => {
            let [hh, mm, ss] = f.clock;
            let h = hh % 12.0 + mm / 60.0;
            let mi = mm + ss / 60.0;
            needle_full(c, r, h * 30.0, r * 0.5, "#f2f2ea", r * 0.1, 0.2, r, r);
            needle_full(c, r, mi * 6.0, r * 0.8, "#f2f2ea", r * 0.07, 0.2, r, r);
            needle_full(c, r, ss * 6.0, r * 0.85, "#e8a020", r * 0.025, 0.2, r, r);
            hub(c, r, 0.1);
        }
        "rclk" => {
            let [hh, mm, _] = f.clock;
            needle_full(c, r, (hh % 12.0 + mm / 60.0) * 30.0, r * 0.5, "#f2f2ea", r * 0.1, 0.2, r, r);
            needle_full(c, r, mm * 6.0, r * 0.8, "#f2f2ea", r * 0.07, 0.2, r, r);
            hub(c, r, 0.1);
        }
        "nozL" | "nozR" => {
            let k = usize::from(key == "nozR");
            needle(c, r, noz_map(v.noz[k]), r * 0.86);
            hub(c, r, 0.1);
        }
        "hyd" | "lox" | "cabin" => {
            let lab = match key {
                "hyd" => "HYD",
                "lox" => "LOX",
                _ => "CABIN",
            };
            txt(c, lab, r, r * 0.62, "#cfcdc0", r * 0.15);
            needle(c, r, lin(0.0, -135.0, 100.0, 135.0, 70.0), r * 0.8);
            hub(c, r, 0.1);
        }
        "ralt" => {
            txt(c, "RADAR ALT", r, r * 0.62, "#cfcdc0", r * 0.12);
            let agl = if s.agl.is_nan() { 0.0 } else { s.agl };
            needle(c, r, lin(0.0, -150.0, 5000.0, 150.0, m::min(5000.0, agl * 3.28)), r * 0.84);
            hub(c, r, 0.1);
        }
        "bdhi" | "rbdhi" => {
            let a = match &s.wpt {
                Some(w) => w.brg * 180.0 / PI,
                None => 0.0,
            };
            needle_full(c, r, a, r * 0.78, "#e8a020", r * 0.05, 0.2, r, r);
            hub(c, r, 0.1);
        }
        "oil" => {
            needle_full(c, r, oil_map(v.oil[0]), r * 0.8, "#f2f2ea", r * 0.08, 0.2, r, r);
            needle_full(c, r, oil_map(v.oil[1]), r * 0.62, "#9fd0e8", r * 0.1, 0.2, r, r);
            hub(c, r, 0.1);
            txt(c, "L", r * 0.7, r * 1.4, "#f2f2ea", r * 0.15);
            txt(c, "R", r * 1.3, r * 1.4, "#9fd0e8", r * 0.15);
        }
        "rwr" | "rrwr" => rwr_draw(c, w, f),
        "rasi" => {
            needle(c, r, asi_map(v.ias), r * 0.86);
            hub(c, r, 0.1);
        }
        "ralt2" => {
            drum(
                c,
                r * 0.5,
                r * 0.72,
                r * 1.0,
                r * 0.28,
                f64::floor(m::max(0.0, v.alt) / 100.0),
                3,
                "#f2f2ea",
                "#050505",
            );
            needle(c, r, (m::max(0.0, v.alt) % 1000.0) / 1000.0 * 360.0, r * 0.86);
            hub(c, r, 0.1);
        }
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------ tapes, readouts

/// a rectangular instrument's drawing (`R.dyn(R.ctx, R.w, R.h, S, A)`)
fn draw_rect(c: &mut Ctx2d, key: &str, w: f64, h: f64, f: &Frame) {
    let (s, a, v) = (&f.s, &f.a, &f.v);
    match key {
        "navRead" => {
            c.set_fill_style("#1a1c1e");
            c.fill_rect(0.0, 0.0, w, h);
            let hd = m::round((deg(a.heading()) + 360.0) % 360.0);
            let gs = m::round(m::hypot2(a.vel.x, a.vel.z) * 1.944);
            let hk = s.tracks.iter().find(|t| t.hooked);
            let wins: [(&str, String); 6] = [
                ("HDG", pad(num(hd), 3)),
                (
                    "TCN",
                    match &s.carrier {
                        Some(cv) => pad(to_fixed(cv.dist / 1852.0, 0), 3),
                        None => "---".into(),
                    },
                ),
                ("GS", pad(num(gs), 3)),
                (
                    "TRK",
                    match hk {
                        Some(t) => to_fixed(t.range / 1852.0, 1),
                        None => "--.-".into(),
                    },
                ),
                ("LAT", to_fixed(a.pos.z / 111000.0, 2)),
                ("LNG", to_fixed(a.pos.x / 111000.0, 2)),
            ];
            for (i, (k, val)) in wins.iter().enumerate() {
                let x = w * (0.04 + i as f64 * 0.16);
                let ww = w * 0.14;
                c.set_fill_style("#050505");
                c.fill_rect(x, h * 0.3, ww, h * 0.6);
                txt(c, k, x + ww / 2.0, h * 0.17, "#cfcdc0", h * 0.22);
                txt_full(
                    c,
                    if s.power { val } else { "" },
                    x + ww / 2.0,
                    h * 0.62,
                    "#ffb040",
                    h * 0.42,
                    "center",
                    MONO,
                    true,
                );
            }
        }
        "uhfRemote" => {
            c.set_fill_style("#050505");
            c.fill_rect(0.0, 0.0, w, h);
            txt_full(
                c,
                if s.power { "243.00" } else { "" },
                w / 2.0,
                h * 0.5,
                "#ffb040",
                h * 0.55,
                "center",
                MONO,
                true,
            );
        }
        "fuelTot" => {
            c.set_fill_style("#16181a");
            c.fill_rect(0.0, 0.0, w, h);
            txt(c, "TOTAL", w / 2.0, h * 0.14, "#cfcdc0", h * 0.14);
            let lb = a.fuel * LB;
            let col = if lb < 2000.0 { "#ffb040" } else { "#f2f2ea" };
            drum(c, w * 0.12, h * 0.3, w * 0.76, h * 0.4, m::round(lb / 10.0) * 10.0, 5, col, "#050505");
            txt(c, "LB", w / 2.0, h * 0.86, "#cfcdc0", h * 0.14);
        }
        "tapeRPM" | "tapeTIT" | "tapeFUEL FLOW" => {
            let (lab, v0, v1, ticks, vals): (&str, f64, f64, &[f64], [f64; 2]) = match key {
                "tapeRPM" => ("RPM", 0.0, 110.0, &[0.0, 20.0, 40.0, 60.0, 80.0, 100.0], v.rpm),
                "tapeTIT" => ("TIT", 0.0, 1300.0, &[0.0, 400.0, 800.0, 1200.0], v.tit),
                _ => ("FF", 0.0, 12000.0, &[0.0, 4000.0, 8000.0, 12000.0], v.ff),
            };
            c.set_fill_style("#0c0d0e");
            c.fill_rect(0.0, 0.0, w, h);
            let y = |val: f64| h * 0.92 - h * 0.82 * clamp((val - v0) / (v1 - v0), 0.0, 1.0);
            txt(c, lab, w / 2.0, h * 0.04, "#ecebe2", w * 0.22);
            for &t in ticks {
                c.set_stroke_style("#ecebe2");
                c.set_line_width(2.0);
                c.begin_path();
                c.move_to(w * 0.42, y(t));
                c.line_to(w * 0.58, y(t));
                c.stroke();
                txt(c, &num(if t >= 1000.0 { t / 100.0 } else { t }), w * 0.5, y(t) - h * 0.018, "#9a988c", w * 0.16);
            }
            for k in 0..2 {
                let yy = y(vals[k]);
                let x = if k > 0 { w * 0.62 } else { w * 0.38 };
                c.set_fill_style(if k > 0 { "#9fd0e8" } else { "#f2f2ea" });
                c.begin_path();
                c.move_to(x, yy);
                c.line_to(if k > 0 { w * 0.96 } else { w * 0.04 }, yy - 7.0);
                c.line_to(if k > 0 { w * 0.96 } else { w * 0.04 }, yy + 7.0);
                c.fill();
            }
            let t = format!("{} {}", num(m::round(vals[0])), num(m::round(vals[1])));
            txt_full(c, &t, w / 2.0, h * 0.97, "#f2f2ea", w * 0.17, "center", MONO, true);
        }
        "aoa" => {
            c.set_fill_style("#0c0d0e");
            c.fill_rect(0.0, 0.0, w, h);
            let y = |u: f64| h - 14.0 - (h - 28.0) * clamp(u, 0.0, 30.0) / 30.0;
            c.set_fill_style("#2db040");
            c.fill_rect(w * 0.18, y(17.5), w * 0.2, y(12.5) - y(17.5));
            c.set_fill_style("#e8c020");
            c.fill_rect(w * 0.18, y(30.0), w * 0.2, y(20.0) - y(30.0));
            for u in 0..=30 {
                let uf = u as f64;
                c.set_stroke_style("#ecebe2");
                c.set_line_width(if u % 5 != 0 { 1.0 } else { 2.0 });
                c.begin_path();
                c.move_to(w * 0.42, y(uf));
                c.line_to(w * (if u % 5 != 0 { 0.55 } else { 0.62 }), y(uf));
                c.stroke();
                if u % 10 == 0 {
                    txt(c, &num(uf), w * 0.8, y(uf), "#ecebe2", w * 0.24);
                }
            }
            c.set_fill_style("#ff9a20");
            let yy = y(v.aoa);
            c.begin_path();
            c.move_to(w * 0.4, yy);
            c.line_to(w * 0.04, yy - 8.0);
            c.line_to(w * 0.04, yy + 8.0);
            c.fill();
        }
        "gearInd" => {
            c.set_fill_style("#16181a");
            c.fill_rect(0.0, 0.0, w, h);
            let (dn, up) = (a.gear > 0.99, a.gear < 0.01);
            for [x, y] in [[w * 0.36, 4.0], [w * 0.04, h * 0.48], [w * 0.68, h * 0.48]] {
                let (ww, hh) = (w * 0.28, h * 0.44);
                if !dn && !up {
                    barber(c, x, y, ww, hh);
                } else {
                    c.set_fill_style("#050505");
                    c.fill_rect(x, y, ww, hh);
                    if dn {
                        c.set_stroke_style("#f2f2ea");
                        c.set_line_width(3.0);
                        c.begin_path();
                        c.arc(x + ww / 2.0, y + hh / 2.0, hh * 0.32, 0.0, TAU);
                        c.stroke();
                    } else {
                        txt(c, "UP", x + ww / 2.0, y + hh / 2.0, "#f2f2ea", hh * 0.5);
                    }
                }
            }
        }
        "fuel" => {
            c.set_fill_style("#0c0d0e");
            c.fill_rect(0.0, 0.0, w, h);
            let lb = a.fuel * LB;
            let feed = m::min(lb / 2.0, 4000.0) / 4000.0;
            for (x, t) in [(w * 0.08, "L"), (w * 0.78, "R")] {
                c.set_stroke_style("#ecebe2");
                c.set_line_width(2.0);
                c.stroke_rect(x, h * 0.12, w * 0.14, h * 0.7);
                c.set_fill_style("#f2f2ea");
                c.fill_rect(x + 3.0, h * 0.12 + h * 0.7 * (1.0 - feed), w * 0.14 - 6.0, h * 0.7 * feed);
                txt(c, t, x + w * 0.07, h * 0.92, "#cfcdc0", h * 0.1);
            }
            txt(c, "TOTAL", w * 0.5, h * 0.12, "#cfcdc0", h * 0.1);
            let col = if lb < 2000.0 { "#ffb040" } else { "#f2f2ea" };
            drum(c, w * 0.3, h * 0.2, w * 0.4, h * 0.24, m::round(lb / 10.0) * 10.0, 5, col, "#050505");
            txt(c, "BINGO", w * 0.5, h * 0.58, "#cfcdc0", h * 0.1);
            let bingo = if s.bingo.is_nan() { 0.0 } else { s.bingo };
            drum(c, w * 0.34, h * 0.66, w * 0.32, h * 0.2, bingo, 4, "#f2f2ea", "#050505");
        }
        _ => {}
    }
}

// ------------------------------------------------------------------------------------------------ CRTs

/// the dice a redraw drew, replayed in order
struct Dice<'a>(std::slice::Iter<'a, f64>);
impl Dice<'_> {
    fn next(&mut self) -> f64 {
        *self.0.next().expect("a redraw drew more dice than its update")
    }
    /// `!S.power || (S.flicker && Math.random() < thr)`
    fn blank(&mut self, s: &TomcatPanel, thr: f64) -> bool {
        !s.power || (s.flicker && self.next() < thr)
    }
}

/// `drawVDI(A, S)`: the contact-analog horizon
fn draw_vdi(c: &mut Ctx2d, w: f64, h: f64, f: &Frame, dice: &mut Dice) {
    let (a, s) = (&f.a, &f.s);
    let (cx, cy, ppd) = (w / 2.0, h * 0.46, h / 46.0);
    c.set_fill_style(BG);
    c.fill_rect(0.0, 0.0, w, h);
    if dice.blank(s, 0.4) {
        return;
    }
    let (pitch, roll) = a.attitude();
    let hd = a.heading();
    c.save();
    c.translate(cx, cy);
    c.rotate(-roll);
    let off = deg(pitch) * ppd;
    c.save();
    c.begin_path();
    c.rect(-w, off, 2.0 * w, 2.0 * h);
    c.clip();
    c.set_fill_style("rgba(30,110,50,0.18)");
    c.fill_rect(-w, off, 2.0 * w, 2.0 * h);
    c.set_stroke_style(DIM);
    c.set_line_width(1.5);
    let ph = ((deg(hd) % 10.0) + 10.0) % 10.0;
    for k in -16..=16 {
        let aa = (k as f64 * 10.0 - ph) * D2R * 0.9;
        c.begin_path();
        c.move_to(m::tan(clamp(aa, -1.4, 1.4)) * 30.0, off);
        c.line_to(m::tan(clamp(aa, -1.4, 1.4)) * 900.0, off + 600.0);
        c.stroke();
    }
    let sp = ((f.now / 1000.0) * a.tas * 0.02) % 1.0;
    for k in 1..12 {
        let d = m::pow(k as f64 - sp, 2.0) * 3.0 + 2.0;
        let y = off + 600.0 / d;
        if y > off + 1.0 {
            c.begin_path();
            c.move_to(-w, y);
            c.line_to(w, y);
            c.stroke();
        }
    }
    c.restore();
    c.set_stroke_style(FG);
    c.set_line_width(3.0);
    c.begin_path();
    c.move_to(-w, off);
    c.line_to(w, off);
    c.stroke();
    c.set_line_width(2.0);
    let mut p = -80;
    while p <= 80 {
        if p != 0 {
            let pf = p as f64;
            let y = off - pf * ppd;
            if y.abs() > h {
                p += 5;
                continue;
            }
            let ww = if p % 10 != 0 { w * 0.06 } else { w * 0.14 };
            c.set_line_dash(if p < 0 { &[6.0, 5.0] } else { &[] });
            c.begin_path();
            c.move_to(-ww, y);
            c.line_to(ww, y);
            c.stroke();
            c.set_line_dash(&[]);
            if p % 10 == 0 {
                ctext(c, &num(pf.abs()), -ww - 18.0, y, 14.0, FG, "center");
                ctext(c, &num(pf.abs()), ww + 18.0, y, 14.0, FG, "center");
            }
        }
        p += 5;
    }
    c.restore();
    // fixed aircraft symbol
    c.set_stroke_style(FG);
    c.set_line_width(4.0);
    c.begin_path();
    c.move_to(cx - 60.0, cy);
    c.line_to(cx - 18.0, cy);
    c.line_to(cx - 9.0, cy + 9.0);
    c.move_to(cx + 60.0, cy);
    c.line_to(cx + 18.0, cy);
    c.line_to(cx + 9.0, cy + 9.0);
    c.stroke();
    c.set_fill_style(FG);
    c.fill_rect(cx - 3.0, cy - 3.0, 6.0, 6.0);
    // bank pointer
    c.save();
    c.translate(cx, cy);
    c.rotate(-roll);
    c.begin_path();
    c.move_to(0.0, -h * 0.4);
    c.line_to(-7.0, -h * 0.4 + 12.0);
    c.line_to(7.0, -h * 0.4 + 12.0);
    c.fill();
    c.restore();
    for aa in [-60.0, -45.0, -30.0, -20.0, -10.0, 0.0, 10.0, 20.0, 30.0, 45.0, 60.0] {
        let r0 = h * 0.42;
        let r1 = h * (if aa % 30.0 != 0.0 { 0.445 } else { 0.46 });
        c.set_line_width(2.0);
        c.begin_path();
        c.move_to(cx + m::sin(aa * D2R) * r0, cy - m::cos(aa * D2R) * r0);
        c.line_to(cx + m::sin(aa * D2R) * r1, cy - m::cos(aa * D2R) * r1);
        c.stroke();
    }
    // approach: ICLS needles
    if let Some(cv) = &s.carrier
        && let Some([gs, loc]) = cv.icls
        && s.mode == "LDG"
    {
        c.set_line_dash(&[5.0, 5.0]);
        c.set_line_width(2.0);
        c.begin_path();
        c.move_to(cx - 80.0, cy + clamp(gs, -1.5, 1.5) * 40.0);
        c.line_to(cx + 80.0, cy + clamp(gs, -1.5, 1.5) * 40.0);
        c.move_to(cx - clamp(loc, -3.0, 3.0) * 22.0, cy - 70.0);
        c.line_to(cx - clamp(loc, -3.0, 3.0) * 22.0, cy + 70.0);
        c.stroke();
        c.set_line_dash(&[]);
    }
    // heading strip at the bottom, mode at the top
    c.set_fill_style(BG);
    c.fill_rect(0.0, h - 34.0, w, 34.0);
    let h0 = (deg(hd) + 360.0) % 360.0;
    let mut aa = f64::ceil((h0 - 20.0) / 5.0) * 5.0;
    while aa <= h0 + 20.0 {
        let x = cx + (aa - h0) * 9.0;
        c.set_stroke_style(FG);
        c.set_line_width(2.0);
        c.begin_path();
        c.move_to(x, h - 34.0);
        c.line_to(x, h - (if aa % 10.0 != 0.0 { 28.0 } else { 24.0 }));
        c.stroke();
        if aa % 10.0 == 0.0 {
            let t = pad(num(m::to_int32(((aa + 360.0) % 360.0) / 10.0) as f64), 2);
            ctext(c, &t, x, h - 13.0, 14.0, FG, "center");
        }
        aa += 5.0;
    }
    c.begin_path();
    c.move_to(cx, h - 36.0);
    c.line_to(cx - 6.0, h - 46.0);
    c.line_to(cx + 6.0, h - 46.0);
    c.fill();
    ctext(c, &s.mode, 34.0, 14.0, 14.0, FG, "center");
    if !s.afcs.is_empty() && s.afcs != "OFF" {
        ctext(c, &s.afcs, w - 8.0, 14.0, 13.0, AMB, "right");
    }
}

/// `drawHSD(A, S)`: the compass rose, TACAN, the waypoint; or the TID repeated
fn draw_hsd(c: &mut Ctx2d, w: f64, f: &Frame, dice: &mut Dice) {
    let (a, s) = (&f.a, &f.s);
    let (cx, cy, r) = (w / 2.0, w / 2.0 + 6.0, w * 0.38);
    c.set_fill_style(BG);
    c.fill_rect(0.0, 0.0, w, w);
    if dice.blank(s, 0.4) {
        return;
    }
    if s.hsd_mode == "TID" {
        draw_tid_into(c, w, f, 0.9);
        ctext(c, "TID", 8.0, 14.0, 13.0, FG, "left");
        return;
    }
    let hd = a.heading();
    c.set_stroke_style(FG);
    c.set_line_width(2.0);
    c.begin_path();
    c.arc(cx, cy, r, 0.0, TAU);
    c.stroke();
    let mut aa = 0;
    while aa < 360 {
        let af = aa as f64;
        let t = af * D2R - hd - PI / 2.0;
        let l = if aa % 30 == 0 {
            14.0
        } else if aa % 10 == 0 {
            9.0
        } else {
            5.0
        };
        c.begin_path();
        c.move_to(cx + m::cos(t) * r, cy + m::sin(t) * r);
        c.line_to(cx + m::cos(t) * (r - l), cy + m::sin(t) * (r - l));
        c.stroke();
        if aa % 30 == 0 {
            let lab = match aa {
                0 => "N".to_string(),
                90 => "E".to_string(),
                180 => "S".to_string(),
                270 => "W".to_string(),
                _ => num(af / 10.0),
            };
            ctext(c, &lab, cx + m::cos(t) * (r - 26.0), cy + m::sin(t) * (r - 26.0), 15.0, FG, "center");
        }
        aa += 5;
    }
    c.set_fill_style(FG);
    c.begin_path();
    c.move_to(cx, cy - 14.0);
    c.line_to(cx - 9.0, cy + 10.0);
    c.line_to(cx, cy + 5.0);
    c.line_to(cx + 9.0, cy + 10.0);
    c.fill();
    c.begin_path();
    c.move_to(cx, cy - r - 2.0);
    c.line_to(cx - 7.0, cy - r - 13.0);
    c.line_to(cx + 7.0, cy - r - 13.0);
    c.fill();
    let ptr = |c: &mut Ctx2d, brg: f64, col: &str, lw: f64, dashed: bool| {
        let t = brg - hd - PI / 2.0;
        c.set_stroke_style(col);
        c.set_line_width(lw);
        if dashed {
            c.set_line_dash(&[8.0, 6.0]);
        }
        c.begin_path();
        c.move_to(cx - m::cos(t) * (r - 10.0), cy - m::sin(t) * (r - 10.0));
        c.line_to(cx + m::cos(t) * (r - 10.0), cy + m::sin(t) * (r - 10.0));
        c.stroke();
        c.set_line_dash(&[]);
        c.set_fill_style(col);
        c.begin_path();
        let (hx, hy) = (cx + m::cos(t) * (r - 4.0), cy + m::sin(t) * (r - 4.0));
        c.move_to(hx, hy);
        c.line_to(hx - m::cos(t - 0.4) * 16.0, hy - m::sin(t - 0.4) * 16.0);
        c.line_to(hx - m::cos(t + 0.4) * 16.0, hy - m::sin(t + 0.4) * 16.0);
        c.fill();
    };
    if let Some(wp) = &s.wpt {
        ptr(c, wp.brg, DIM, 3.0, true);
    }
    if let Some(cv) = &s.carrier {
        ptr(c, cv.brg, FG, 4.0, false);
    }
    let tr = m::atan2(a.vel.x, -a.vel.z) - hd - PI / 2.0;
    if a.tas > 10.0 {
        c.set_fill_style(FG);
        c.begin_path();
        c.arc(cx + m::cos(tr) * (r - 20.0), cy + m::sin(tr) * (r - 20.0), 4.0, 0.0, TAU);
        c.fill();
    }
    ctext(c, &pad(num(m::round((deg(hd) + 360.0) % 360.0)), 3), cx, 16.0, 16.0, FG, "center");
    if let Some(cv) = &s.carrier {
        ctext(c, "TCN  CV", 8.0, w - 40.0, 12.0, FG, "left");
        ctext(c, &format!("{} NM", to_fixed(cv.dist / 1852.0, 1)), 8.0, w - 22.0, 14.0, FG, "left");
    }
    if let Some(wp) = &s.wpt {
        let name: String = String::from_utf16_lossy(&wp.name.encode_utf16().take(9).collect::<Vec<u16>>());
        ctext(c, &name, w - 8.0, w - 40.0, 12.0, DIM, "right");
        ctext(c, &format!("{} NM", to_fixed(wp.dist / 1852.0, 1)), w - 8.0, w - 22.0, 14.0, DIM, "right");
    }
    ctext(c, "NAV", 8.0, 14.0, 13.0, FG, "left");
}

/// `drawTIDInto(c, W, A, S, k)`: ownship at the bottom centre, tracks with velocity leaders
fn draw_tid_into(c: &mut Ctx2d, w: f64, f: &Frame, k: f64) {
    let (a, s) = (&f.a, &f.s);
    let (cx, cy, rpx) = (w / 2.0, w * 0.86, w * 0.78);
    let hd = a.heading();
    let rng = if s.tid_range != 0.0 && !s.tid_range.is_nan() { s.tid_range } else { f.tid_range };
    c.set_stroke_style(FAINT);
    c.set_line_width(2.0);
    for fr in [0.25, 0.5, 0.75, 1.0] {
        c.begin_path();
        c.arc(cx, cy, rpx * fr, -PI / 2.0 - 1.15, -PI / 2.0 + 1.15);
        c.stroke();
    }
    for aa in [-65.0, 0.0, 65.0] {
        let t = aa * D2R - PI / 2.0;
        c.begin_path();
        c.move_to(cx, cy);
        c.line_to(cx + m::cos(t) * rpx, cy + m::sin(t) * rpx);
        c.stroke();
    }
    for t in &s.tracks {
        let rel = t.brg - hd;
        let r = t.range / rng;
        if r > 1.05 {
            continue;
        }
        let x = cx + m::sin(rel) * r * rpx;
        let y = cy - m::cos(rel) * r * rpx;
        let col = if t.hooked { AMB } else { FG };
        let sz = 9.0 * k;
        c.set_stroke_style(col);
        c.set_fill_style(col);
        c.set_line_width(2.5);
        if t.ship {
            c.begin_path();
            c.move_to(x - sz, y);
            c.line_to(x - sz * 0.6, y + sz * 0.8);
            c.line_to(x + sz * 0.6, y + sz * 0.8);
            c.line_to(x + sz, y);
            c.stroke();
        } else {
            c.begin_path();
            c.move_to(x - sz, y + sz * 0.4);
            c.line_to(x, y - sz * 0.7);
            c.line_to(x + sz, y + sz * 0.4);
            c.stroke();
        }
        c.begin_path();
        c.move_to(x, y);
        c.line_to(
            x + m::sin(t.vrel_hdg - hd) * t.vrel_spd * 0.18 * k,
            y - m::cos(t.vrel_hdg - hd) * t.vrel_spd * 0.18 * k,
        );
        c.stroke();
        ctext(c, &pad(num(t.n), 2), x + 14.0 * k, y - 10.0 * k, 11.0 * k, DIM, "left");
        if t.hooked {
            c.stroke_rect(x - 13.0 * k, y - 13.0 * k, 26.0 * k, 26.0 * k);
            if t.locked {
                c.begin_path();
                c.arc(x, y, 18.0 * k, 0.0, TAU);
                c.stroke();
            }
        }
    }
    c.set_fill_style(FG);
    c.begin_path();
    c.move_to(cx, cy - 12.0);
    c.line_to(cx - 8.0, cy + 8.0);
    c.line_to(cx + 8.0, cy + 8.0);
    c.fill();
    ctext(c, &format!("{} NM", to_fixed(rng / 1852.0, 1)), w - 10.0, w * 0.06, 12.0 * k, DIM, "right");
}

/// `drawTID(A, S)`
fn draw_tid(c: &mut Ctx2d, w: f64, f: &Frame, dice: &mut Dice) {
    let s = &f.s;
    c.set_fill_style(BG);
    c.fill_rect(0.0, 0.0, w, w);
    if dice.blank(s, 0.4) {
        return;
    }
    draw_tid_into(c, w, f, 1.3);
    let hk = s.tracks.iter().find(|t| t.hooked);
    ctext(c, &format!("TWS  {} TRK", s.tracks.len()), w * 0.18, w * 0.1, 18.0, FG, "center");
    ctext(c, if s.lock { "STT" } else { "RWS" }, w * 0.82, w * 0.16, 18.0, if s.lock { AMB } else { FG }, "center");
    if let Some(h) = hk {
        let b = (deg(h.brg) + 360.0) % 360.0;
        ctext(c, &format!("TRK {}  {}", pad(num(h.n), 2), h.name), w / 2.0, w * 0.2, 18.0, AMB, "center");
        let t = format!("BRG {}  RNG {}  ALT {}", pad(num(m::round(b)), 3), to_fixed(h.range / 1852.0, 1), h.alt);
        ctext(c, &t, w / 2.0, w * 0.26, 16.0, FG, "center");
    }
    let t = format!("{}  {}", s.wpn, if s.arm { "ARM" } else { "SAFE" });
    ctext(c, &t, w / 2.0, w * 0.95, 16.0, if s.arm { AMB } else { FG }, "center");
}

/// `drawDDD(A, S)`: the pulse-doppler B-scope, raw returns and the STT gate
fn draw_ddd(c: &mut Ctx2d, w: f64, h: f64, f: &Frame, dice: &mut Dice) {
    let s = &f.s;
    c.set_fill_style(BG);
    c.fill_rect(0.0, 0.0, w, h);
    if dice.blank(s, 0.4) {
        return;
    }
    let (l, r, t, b) = (30.0, w - 16.0, 14.0, h - 22.0);
    let rng = if s.tid_range != 0.0 && !s.tid_range.is_nan() { s.tid_range } else { f.tid_range };
    c.set_stroke_style(FAINT);
    c.set_line_width(1.0);
    c.stroke_rect(l, t, r - l, b - t);
    for i in 1..4 {
        let y = t + (b - t) * i as f64 / 4.0;
        c.begin_path();
        c.move_to(l, y);
        c.line_to(r, y);
        c.stroke();
    }
    for _ in 0..60 {
        c.set_fill_style("rgba(80,220,110,0.18)");
        let x = l + dice.next() * (r - l);
        let y = b - dice.next() * (b - t) * 0.25;
        c.fill_rect(x, y, 3.0, 2.0);
    }
    let sweep = (f.now / 1000.0 * 0.9) % 2.0;
    let sx = l + (r - l) * (if sweep < 1.0 { sweep } else { 2.0 - sweep });
    c.set_stroke_style(DIM);
    c.begin_path();
    c.move_to(sx, t);
    c.line_to(sx, b);
    c.stroke();
    for k in &s.tracks {
        let x = l + (r - l) * clamp((deg(k.az) + 65.0) / 130.0, 0.0, 1.0);
        let y = b - (b - t) * clamp(k.range / rng, 0.0, 1.0);
        c.set_fill_style(if k.hooked { AMB } else { FG });
        c.fill_rect(x - 6.0, y - 2.0, 12.0, 4.0);
        if k.locked {
            c.set_stroke_style(AMB);
            c.set_line_width(2.0);
            c.stroke_rect(x - 12.0, y - 8.0, 24.0, 16.0);
            c.begin_path();
            c.move_to(l, y);
            c.line_to(l + 12.0, y);
            c.move_to(r - 12.0, y);
            c.line_to(r, y);
            c.stroke();
        }
    }
    ctext(c, if s.lock { "PD STT" } else { "PD SRCH" }, l, h - 8.0, 12.0, FG, "left");
    ctext(c, &to_fixed(rng / 1852.0, 1), r, h - 8.0, 12.0, FG, "right");
}

/// `drawCaut(S)`: the caution / advisory panel
fn draw_caut(c: &mut Ctx2d, s: &TomcatPanel) {
    c.set_fill_style("#0a0b0c");
    c.fill_rect(0.0, 0.0, 480.0, 462.0);
    for (i, t) in CAUTS.iter().enumerate() {
        let x = (i % 4) as f64 * 120.0 + 3.0;
        let y = (i / 4) as f64 * 66.0 + 3.0;
        let l = s.cautions.iter().any(|c| c == t) && s.ess;
        let adv = ADVS.contains(t);
        c.set_fill_style(if l { if adv { "#40d050" } else { "#e8a010" } } else { "#1d1f1c" });
        c.fill_rect(x, y, 114.0, 60.0);
        txt(c, t, x + 57.0, y + 31.0, if l { "#111" } else { "#55584f" }, if t.len() > 9 { 15.0 } else { 18.0 });
    }
}

// ------------------------------------------------------------------------------------------------ the HUD

const HUD_Z: f64 = -6.12;
const HUD_CY: f64 = 1.05;
const HUD_HW: f64 = 0.13;
const HUD_HH: f64 = 0.12;
const HUD_W: f64 = 560.0;
const HUD_H: f64 = 518.0;

/// `projLocal(d)`: a direction in the cockpit's frame onto the combiner, from the pilot's eye (`TEYE_L[0]`)
fn proj_local(d: Vector3) -> Option<[f64; 2]> {
    if d.z > -1e-4 {
        return None;
    }
    let e = Vector3::new(0.0, 1.04, -5.45);
    let t = (HUD_Z - e.z) / d.z;
    let x = e.x + d.x * t;
    let y = e.y + d.y * t - HUD_CY;
    Some([HUD_W / 2.0 + x / HUD_HW * HUD_W / 2.0, HUD_H / 2.0 - y / HUD_HH * HUD_H / 2.0])
}
fn proj_world_dir(f: &Frame, dw: Vector3) -> Option<[f64; 2]> {
    proj_local(dw.apply_quaternion(f.iq))
}
fn proj_world_pt(f: &Frame, p: Vector3) -> Option<[f64; 2]> {
    let v = p.sub(f.eye).apply_quaternion(f.iq);
    if v.z > -0.5 {
        return None;
    }
    proj_local(v.normalize())
}
fn on_glass(p: Option<[f64; 2]>) -> Option<[f64; 2]> {
    p.filter(|p| p[0] > 4.0 && p[0] < HUD_W - 4.0 && p[1] > 4.0 && p[1] < HUD_H - 4.0)
}

/// `drawHUD(A, S)`: the AVG-12's symbology, conformal from the pilot's eye
fn draw_hud(c: &mut Ctx2d, f: &Frame, dice: &mut Dice) {
    let (a, s) = (&f.a, &f.s);
    let (w, h) = (HUD_W, HUD_H);
    c.clear_rect(0.0, 0.0, w, h);
    if dice.blank(s, 0.35) {
        return;
    }
    c.save();
    c.set_stroke_style(GRN);
    c.set_fill_style(GRN);
    c.set_line_width(3.2);
    c.set_shadow_color("rgba(80,255,110,.8)");
    c.set_shadow_blur(4.0);
    let tt = |c: &mut Ctx2d, t: &str, x: f64, y: f64, al: &str, sz: f64| {
        c.set_font(&format!("bold {}px {MONO}", num(m::round(sz * 1.65))));
        c.set_text_align(al);
        c.set_text_baseline("alphabetic");
        c.fill_text(t, x, y);
    };
    let mode = s.mode.as_str();
    // waterline: the 1980 "W"
    if let Some([x, y]) = proj_local(Vector3::new(0.0, 0.0, -1.0)) {
        line(c, x - 16.0, y, x - 8.0, y);
        line(c, x - 8.0, y, x - 4.0, y + 7.0);
        line(c, x - 4.0, y + 7.0, x, y);
        line(c, x, y, x + 4.0, y + 7.0);
        line(c, x + 4.0, y + 7.0, x + 8.0, y);
        line(c, x + 8.0, y, x + 16.0, y);
    }
    let mut vv = None;
    if a.tas > 8.0
        && let Some(p) = proj_world_dir(f, a.vel.normalize())
    {
        vv = Some([clamp(p[0], 20.0, w - 20.0), clamp(p[1], 20.0, h - 20.0)]);
    }
    let (fx, fy) = match vv {
        Some([x, y]) => (x, y),
        None => (w / 2.0, h / 2.0),
    };
    // pitch ladder: conformal, every 5°, solid above, dashed below (horizon long)
    let hv = if a.tas > 8.0 { m::atan2(a.vel.x, -a.vel.z) } else { a.heading() };
    let mut k = -85;
    while k <= 85 {
        let e = k as f64 * D2R;
        let mk = |dpsi: f64| {
            proj_world_dir(f, Vector3::new(m::sin(hv + dpsi) * m::cos(e), m::sin(e), -m::cos(hv + dpsi) * m::cos(e)))
        };
        let half = if k == 0 { 0.24 } else { 0.07 };
        let gap = if k == 0 { 0.03 } else { 0.022 };
        let (a0, a1, b0, b1) = (mk(-half), mk(-gap), mk(gap), mk(half));
        if let (Some(a0), Some(a1), Some(b0), Some(b1)) = (a0, a1, b0, b1)
            && !(m::max(a0[1], b1[1]) < -40.0 || m::min(a0[1], b1[1]) > h + 40.0)
        {
            c.set_line_dash(if k < 0 { &[7.0, 6.0] } else { &[] });
            line(c, a0[0], a0[1], a1[0], a1[1]);
            line(c, b0[0], b0[1], b1[0], b1[1]);
            c.set_line_dash(&[]);
            if k != 0 && k % 10 == 0 {
                tt(c, &num((k as f64).abs()), a0[0] - 12.0, a0[1] + 6.0, "right", 13.0);
            }
        }
        k += 5;
    }
    // velocity vector
    c.begin_path();
    c.arc(fx, fy, 7.0, 0.0, TAU);
    c.stroke();
    line(c, fx - 7.0, fy, fx - 20.0, fy);
    line(c, fx + 7.0, fy, fx + 20.0, fy);
    line(c, fx, fy - 7.0, fx, fy - 14.0);
    // heading scale
    {
        let hd = (deg(a.heading()) + 360.0) % 360.0;
        let (cx, y) = (w / 2.0, 30.0);
        let mut aa = f64::ceil((hd - 14.0) / 5.0) * 5.0;
        while aa <= hd + 14.0 {
            let x = cx + (aa - hd) * 11.0;
            line(c, x, y, x, y + (if aa % 10.0 != 0.0 { 6.0 } else { 11.0 }));
            if aa % 10.0 == 0.0 {
                let t = pad(num(m::to_int32(((aa + 360.0) % 360.0) / 10.0) as f64), 2);
                tt(c, &t, x, y - 4.0, "center", 13.0);
            }
            aa += 5.0;
        }
        line(c, cx, y + 14.0, cx - 5.0, y + 21.0);
        line(c, cx, y + 14.0, cx + 5.0, y + 21.0);
    }
    // airspeed (left) and altitude (right) as numbers; Mach and g under the speed
    tt(c, &num(m::round(a.eas * KT)), 72.0, h / 2.0 - 22.0, "center", 19.0);
    c.stroke_rect(26.0, h / 2.0 - 54.0, 92.0, 42.0);
    let ftv = a.pos.y * FT;
    tt(c, &num(m::round(ftv / 10.0) * 10.0), w - 76.0, h / 2.0 - 22.0, "center", 19.0);
    c.stroke_rect(w - 132.0, h / 2.0 - 54.0, 112.0, 42.0);
    if s.agl < 300.0 {
        tt(c, &format!("{} R", num(m::round(s.agl * FT / 10.0) * 10.0)), w - 76.0, h / 2.0 + 14.0, "center", 14.0);
    }
    tt(c, &to_fixed(a.mach, 2), 72.0, h / 2.0 + 14.0, "center", 14.0);
    if mode == "A/A" || a.nz > 3.0 {
        tt(c, &format!("{}G", to_fixed(a.nz, 1)), 72.0, h / 2.0 + 42.0, "center", 14.0);
    }
    tt(c, mode, 50.0, h - 18.0, "center", 13.0);
    // landing: AoA "E" bracket against the velocity vector, ICLS needles
    if mode == "LDG" || (mode == "T.O." && !a.on_ground && a.gear > 0.5) {
        let bx = fx - 34.0;
        let u = units(a.alpha);
        let by = fy - (u - 15.0) * 4.0;
        line(c, bx, by - 20.0, bx, by + 20.0);
        line(c, bx, by - 20.0, bx + 7.0, by - 20.0);
        line(c, bx, by + 20.0, bx + 7.0, by + 20.0);
        line(c, bx, by, bx + 7.0, by);
        if let Some(cv) = &s.carrier
            && let Some([gs, loc]) = cv.icls
        {
            let (cx, cy) = (w / 2.0, h / 2.0 + 10.0);
            c.set_line_dash(&[3.0, 4.0]);
            line(c, cx - 70.0, cy + clamp(gs, -1.5, 1.5) * 50.0, cx + 70.0, cy + clamp(gs, -1.5, 1.5) * 50.0);
            line(c, cx - clamp(loc, -3.0, 3.0) * 25.0, cy - 70.0, cx - clamp(loc, -3.0, 3.0) * 25.0, cy + 70.0);
            c.set_line_dash(&[]);
        }
    }
    if let Some(cv) = &s.carrier
        && let Some(p) = on_glass(proj_world_pt(f, cv.pos))
    {
        c.stroke_rect(p[0] - 9.0, p[1] - 3.0, 18.0, 6.0);
        line(c, p[0] + 3.0, p[1] - 3.0, p[0] + 3.0, p[1] - 9.0);
    }
    // weapons
    if mode == "A/A" {
        let wp = s.wpn.as_str();
        if wp == "SW"
            && let Some(sk) = &s.seeker
            && let Some(p) = proj_world_dir(f, sk.dir)
        {
            c.begin_path();
            c.arc(p[0], p[1], if sk.locked { 13.0 } else { 34.0 }, 0.0, TAU);
            c.stroke();
        }
        if (wp == "SP" || wp == "PH")
            && let Some(tg) = &s.tgt
        {
            let p = proj_world_pt(f, tg.pos);
            let (cx, cy) = (w / 2.0, h / 2.0);
            c.begin_path();
            c.arc(cx, cy, 60.0, 0.0, TAU);
            c.stroke();
            if let Some(p) = p {
                let dx = clamp(p[0] - cx, -80.0, 80.0);
                let dy = clamp(p[1] - cy, -80.0, 80.0);
                c.begin_path();
                c.arc(cx + dx * 0.75, cy + dy * 0.75, 4.0, 0.0, TAU);
                c.fill();
            }
        }
        let count = if s.count != 0.0 && !s.count.is_nan() { s.count } else { 0.0 };
        tt(c, &format!("{wp}  {}", num(count)), w / 2.0, h - 18.0, "center", 14.0);
    } else if mode == "A/G" {
        tt(c, "GUN  A/G", w / 2.0, h - 18.0, "center", 14.0);
    }
    if let Some(tg) = &s.tgt {
        // target diamond on the radar track, range, the IN RANGE cue
        if let Some(p) = on_glass(proj_world_pt(f, tg.pos)) {
            c.begin_path();
            c.move_to(p[0], p[1] - 14.0);
            c.line_to(p[0] + 14.0, p[1]);
            c.line_to(p[0], p[1] + 14.0);
            c.line_to(p[0] - 14.0, p[1]);
            c.close_path();
            c.stroke();
            if tg.lock {
                c.begin_path();
                c.arc(p[0], p[1], 20.0, 0.0, TAU);
                c.stroke();
            }
        }
        tt(c, &to_fixed(tg.range / 1852.0, 1), w - 64.0, h / 2.0 + 46.0, "center", 14.0);
        if tg.shoot == Some(true) && f.now % 600.0 < 400.0 {
            tt(c, "SHOOT", w / 2.0, h - 46.0, "center", 20.0);
        }
    }
    if let Some(pp) = s.pipper
        && let Some(p) = on_glass(proj_world_pt(f, pp))
    {
        c.begin_path();
        c.arc(p[0], p[1], 22.0, 0.0, TAU);
        c.stroke();
        c.fill_rect(p[0] - 2.0, p[1] - 2.0, 4.0, 4.0);
        if let Some(tg) = &s.tgt {
            let fr = clamp(tg.range / 1200.0, 0.0, 1.0);
            c.set_line_width(4.0);
            c.begin_path();
            c.arc(p[0], p[1], 26.0, -PI / 2.0, -PI / 2.0 + fr * TAU);
            c.stroke();
            c.set_line_width(2.4);
        }
    }
    // cues
    if let Some(cat) = &a.cat {
        tt(c, if cat == "hold" { "CAT  -  MIL TO LAUNCH" } else { "CAT" }, w / 2.0, h - 70.0, "center", 14.0);
    }
    if a.wire {
        tt(c, &format!("WIRE {}", num(a.trap_wire)), w / 2.0, h - 70.0, "center", 17.0);
    }
    if let Some(cue) = s.stall_cue.as_deref().filter(|q| !q.is_empty())
        && f.now % 500.0 < 330.0
    {
        tt(c, cue, w / 2.0, h / 2.0 + 74.0, "center", 17.0);
    }
    if !s.afcs.is_empty() && s.afcs != "OFF" {
        tt(c, &s.afcs, w - 62.0, h - 18.0, "center", 13.0);
    }
    c.restore();
}

// ------------------------------------------------------------------------------------------------ the contract

impl TomcatCockpit {
    /// Every canvas texture the cockpit's materials name, in creation order (`tomcatcockpit.*`): the names
    /// [`TomcatCockpit::draw_canvas`] answers.
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.name.clone()).collect()
    }

    /// The pre-rendered face of gauge `i` (`gauge(key, size, face, dyn)`'s `bg`: the `drawImage` source), `None` for
    /// the faceless (both attitude indicators, both RWR scopes). Drawn on each call (a face is a few hundred calls).
    pub fn gauge_face(&self, i: usize) -> Option<Arc<Tape>> {
        let g = self.gauges.get(i)?;
        let mut c = Ctx2d::new(g.size, g.size);
        draw_face(&mut c, g.key, g.size as f64).then(|| Arc::new(c.into_tape()))
    }

    /// The named canvas as the JS would have it now: a static one always the same; a redrawn one as its last redraw
    /// left it (from the frame of the update that redrew it); one the JS has not drawn on yet, blank. `None` for a
    /// name the cockpit does not have. `measure` is the program's font metrics (no drawing here lays text out by
    /// measure).
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        let cv = self.canvases.iter().find(|c| c.name == name)?;
        let (w, h) = (cv.width as f64, cv.height as f64);
        let mut c = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        let short = name.strip_prefix("tomcatcockpit.").unwrap_or(name);
        let drawn = self.panel.drawn.get(name);
        if let Some(key) = short.strip_prefix("gauge.") {
            let i = self.gauges.iter().position(|g| g.key == key)?;
            if let Some(d) = drawn {
                c.clear_rect(0.0, 0.0, w, w);
                if let Some(face) = self.gauge_face(i) {
                    c.draw_image(&face, 0.0, 0.0);
                }
                draw_dyn(&mut c, key, i, w, &d.f);
            }
        } else if let Some(key) = short.strip_prefix("rect.") {
            if let Some(d) = drawn {
                draw_rect(&mut c, key, w, h, &d.f);
            }
        } else if let Some(rest) = short.strip_prefix("lamp.").or_else(|| short.strip_prefix("idx.").map(|_| short)) {
            let (key, state) = rest.rsplit_once('.')?;
            let (_, text, cols) = LAMP_TEXT.iter().find(|l| l.0 == key)?;
            if key.starts_with("idx.") {
                draw_idx(&mut c, key, if state == "on" { cols.0 } else { cols.1 });
            } else {
                draw_lamp(&mut c, w, h, text, *cols, state == "on");
            }
        } else {
            let mut dice = Dice(drawn.map(|d| d.dice.as_slice()).unwrap_or(&[]).iter());
            match short {
                "panelArt" => draw_panel_art(&mut c),
                "consoleL" => draw_console(&mut c, true),
                "consoleR" => draw_console(&mut c, false),
                "rioArt" => draw_rio_art(&mut c),
                "dddArt" => draw_ddd_art(&mut c, w, h),
                "kneeL" => draw_rio_panel(
                    &mut c,
                    w,
                    h,
                    "SYSTEM TEST",
                    &[
                        ("PWR", 0.25, 0.3, 8.0),
                        ("TEST", 0.7, 0.3, 8.0),
                        ("L", 0.21, 0.42, 8.0),
                        ("R", 0.5, 0.42, 8.0),
                        ("ESS", 0.79, 0.42, 8.0),
                        ("ON", 0.5, 0.58, 8.0),
                        ("OFF", 0.5, 0.68, 8.0),
                        ("GND PWR", 0.25, 0.9, 8.0),
                        ("SYSTEM POWER", 0.5, 0.95, 7.0),
                    ],
                    &[[0.7, 0.25, 12.0]],
                ),
                "armament" => draw_rio_panel(
                    &mut c,
                    w,
                    h,
                    "ARMAMENT",
                    &[
                        ("MISSILE PREP", 0.5, 0.14, 8.0),
                        ("PH", 0.2, 0.36, 8.0),
                        ("SP", 0.5, 0.36, 8.0),
                        ("SW", 0.8, 0.36, 8.0),
                        ("SELECT", 0.5, 0.52, 7.0),
                        ("STT", 0.22, 0.6, 7.0),
                        ("LAUNCH", 0.78, 0.6, 7.0),
                        ("MSL MODE", 0.25, 0.72, 7.0),
                        ("SELECT", 0.75, 0.72, 7.0),
                        ("NORM", 0.3, 0.9, 7.0),
                        ("BORE", 0.5, 0.9, 7.0),
                        ("ACM", 0.7, 0.9, 7.0),
                        ("JETT", 0.25, 0.95, 7.0),
                    ],
                    &[],
                ),
                "ecm" => draw_rio_panel(
                    &mut c,
                    w,
                    h,
                    "ECM DISPLAY",
                    &[
                        ("ALR-45", 0.5, 0.11, 9.0),
                        ("AUD", 0.2, 0.92, 8.0),
                        ("BRT", 0.5, 0.92, 8.0),
                        ("DIM", 0.8, 0.92, 8.0),
                    ],
                    &[[0.2, 0.84, 10.0], [0.5, 0.84, 10.0], [0.8, 0.84, 10.0]],
                ),
                "rioConsoleL" => {
                    draw_rio_console(&mut c, -1.0, w, h);
                }
                "rioConsoleR" => {
                    let win = draw_rio_console(&mut c, 1.0, w, h);
                    if let (Some(wn), Some(cm)) = (win, self.panel.cm_drawn) {
                        draw_cm_window(&mut c, wn, cm);
                    }
                }
                "hud" => {
                    if let Some(d) = drawn {
                        draw_hud(&mut c, &d.f, &mut dice);
                    }
                }
                "crt.vdi" => {
                    if let Some(d) = drawn {
                        draw_vdi(&mut c, w, h, &d.f, &mut dice);
                    }
                }
                "crt.hsd" => {
                    if let Some(d) = drawn {
                        draw_hsd(&mut c, w, &d.f, &mut dice);
                    }
                }
                "tid" => {
                    if let Some(d) = drawn {
                        draw_tid(&mut c, w, &d.f, &mut dice);
                    }
                }
                "crt.ddd" => {
                    if let Some(d) = drawn {
                        draw_ddd(&mut c, w, h, &d.f, &mut dice);
                    }
                }
                "caut" => {
                    if let Some(d) = drawn {
                        draw_caut(&mut c, &d.f.s);
                    }
                }
                _ => return None,
            }
        }
        Some(c.into_tape())
    }
}
