//! `game/js/jetcockpit.js`, the drawings: every canvas of the F/A-18A cockpit as the JS's calls on a [`Ctx2d`],
//! compared with the JS on the recording canvas by tools/golden/models/canvas-jetcockpit.mjs.
//!
//! Static (at the build): `drawArt` (the panel art and the two consoles), the caption lamps' faces. Redrawn by
//! `update` (crate::jetupdate), each from the [`JetFrame`] of the update that last redrew it: the HUD, both DDIs and
//! their pages, the HI, the EFD, the standby instruments, the caution lights, the gear lights, the UFC, the RWR scope
//! (units/defence/cm.js `drawRwr`, 'alr': crate::rwrscope), the threat lights and ALE-39 counters, the advisory lights.
//!
//! Not drawn here: the HI's moving map under the HSI (`S.drawMap(c, scale)`: the world's drawing, main.js's, between
//! the HI's `translate(-J.pos.x, -J.pos.z)` and its `restore()`): [`JetCockpit::draw_canvas_with_map`] takes it.

use crate::jetcockpit::{JetCockpit, PAGES, PanelFo1};
use crate::jetupdate::{FT, JetFrame, JetPanel, KT, LB, adv_lights, clamp, deg, threat_lights};
use crate::rwrscope::draw_rwr;
use ngc_canvas::{Ctx2d, Measure, Tape};
use ngc_core::jsmath as m;
use ngc_core::jsutil::{js_num_str, to_fixed};
use ngc_core::three::Vector3;
use std::f64::consts::PI;

/// main.js `S.drawMap(c, scale)`: the world under the HI, drawn in the world's frame
pub type WorldMap<'a> = &'a dyn Fn(&mut Ctx2d, f64);

const FONT: &str = "Consolas, \"Liberation Mono\", monospace";
const GRN: &str = "#6dff7c";
/// `PAL`: the DDIs are monochrome green CRTs
const BG: &str = "#020a04";
const FG: &str = "#56f070";
const DIM: &str = "#2a8a3a";
const AMB: &str = "#c4ffc0";
const RED: &str = "#eaffe6";
const CY: &str = "#8cff9a";
const WH: &str = "#dcffd8";

fn num(x: f64) -> String {
    js_num_str(x)
}
fn pad(s: String, n: usize, ch: char) -> String {
    let len = s.encode_utf16().count();
    if len >= n { s } else { format!("{}{}", ch.to_string().repeat(n - len), s) }
}
/// the cockpit's own `txt(ctx, t, x, y, col = PAL.fg, size = 16, align = 'left')` (no baseline set)
#[allow(clippy::too_many_arguments)]
fn txt(c: &mut Ctx2d, t: &str, x: f64, y: f64, col: &str, size: f64, align: &str) {
    c.set_fill_style(col);
    c.set_font(&format!("bold {}px {FONT}", num(size)));
    c.set_text_align(align);
    c.fill_text(t, x, y);
}
fn line(c: &mut Ctx2d, x0: f64, y0: f64, x1: f64, y1: f64) {
    c.begin_path();
    c.move_to(x0, y0);
    c.line_to(x1, y1);
    c.stroke();
}

// ------------------------------------------------------------------------------------------------ static

/// `drawArt()`: the panel art (960 x 620, 1000 px a metre)
fn draw_panel_art(c: &mut Ctx2d) {
    let (ddi, bez_s, hi, ufc, efd, stby, rwr, adv, thr, caut) = (
        PanelFo1::DDI,
        PanelFo1::DDI_BEZ,
        PanelFo1::HI,
        PanelFo1::UFC,
        PanelFo1::EFD,
        PanelFo1::STBY,
        PanelFo1::RWR,
        PanelFo1::ADV,
        PanelFo1::THR,
        PanelFo1::CAUT,
    );
    let (arm, jett, gear, hook) = (PanelFo1::ARM, PanelFo1::JETT, PanelFo1::GEAR, PanelFo1::HOOK);
    let (w, h) = (960.0, 620.0);
    let px = |x: f64| (x + 0.48) * 1000.0;
    let py = |y: f64| (0.3 - y) * 1000.0;
    c.set_fill_style("#2b3036");
    c.fill_rect(0.0, 0.0, w, h);
    c.set_stroke_style("#4b5258");
    c.set_line_width(3.0);
    c.stroke_rect(4.0, 4.0, w - 8.0, h - 8.0);
    let bez = |c: &mut Ctx2d, cx: f64, cy: f64, s: f64| {
        c.set_fill_style("#16181b");
        c.fill_rect(px(cx - s / 2.0), py(cy + s / 2.0), s * 1000.0, s * 1000.0);
        c.set_stroke_style("#555c62");
        c.stroke_rect(px(cx - s / 2.0), py(cy + s / 2.0), s * 1000.0, s * 1000.0);
    };
    bez(c, -ddi[0], ddi[1], bez_s);
    bez(c, ddi[0], ddi[1], bez_s);
    bez(c, hi[0], hi[1], hi[2] + 0.04);
    bez(c, efd[0], efd[1], efd[2] + 0.02);
    bez(c, stby[0], stby[1], stby[2] + 0.015);
    bez(c, ufc[0], ufc[1], ufc[2] + 0.02);
    bez(c, rwr[0], rwr[1], rwr[2] + 0.012);
    bez(c, adv[0], adv[1], adv[2] + 0.01);
    bez(c, thr[0], thr[1], thr[2] + 0.01);
    bez(c, caut[0], caut[1], caut[3] + 0.012);
    c.set_fill_style("#e8e4d0");
    c.set_font(&format!("bold 12px {FONT}"));
    c.set_text_align("center");
    let lab = |c: &mut Ctx2d, t: &str, x: f64, y: f64| c.fill_text(t, px(x), py(y));
    lab(c, "MASTER ARM", arm[0], arm[1] + 0.055);
    lab(c, "ARM", arm[0], arm[1] + 0.035);
    lab(c, "SAFE", arm[0], arm[1] - 0.045);
    lab(c, "EMER", jett[0], jett[1] + 0.045);
    lab(c, "JETT", jett[0], jett[1] - 0.035);
    lab(c, "RWR", rwr[0], rwr[1] - rwr[2] / 2.0 - 0.018);
    lab(c, "LDG GEAR", gear[0], gear[1] + 0.095);
    lab(c, "HOOK", hook[0], hook[1] - 0.06);
    lab(c, "CAUTION LIGHTS", caut[0], caut[1] - caut[3] / 2.0 - 0.02);
    lab(c, "EFD", efd[0], efd[1] - efd[3] / 2.0 - 0.02);
    lab(c, "STBY", stby[0], stby[1] - stby[2] / 2.0 - 0.02);
    lab(c, "LEFT DDI", -ddi[0], ddi[1] - bez_s / 2.0 - 0.016);
    lab(c, "RIGHT DDI", ddi[0], ddi[1] - bez_s / 2.0 - 0.016);
    lab(c, "HORIZONTAL INDICATOR", hi[0], hi[1] - hi[2] / 2.0 - 0.035);
    c.set_font(&format!("bold 11px {FONT}"));
    let by = ddi[1] + bez_s / 2.0 + 0.008;
    let hy = hi[1] + hi[2] / 2.0 + 0.028;
    for (i, pg) in PAGES.iter().enumerate() {
        lab(c, pg, -ddi[0] - 0.06 + i as f64 * 0.03, by);
        lab(c, pg, ddi[0] - 0.06 + i as f64 * 0.03, by);
    }
    for (i, pg) in ["N/T", "SCL+", "SCL-"].iter().enumerate() {
        lab(c, pg, -0.03 + i as f64 * 0.03, hy);
    }
}

/// the consoles' art (200 x 640)
fn draw_console(c: &mut Ctx2d, left: bool) {
    let items: &[(&str, &str, f64)] = if left {
        &[("FLAPS", "AUTO HALF FULL", -4.48), ("THROTTLES", "IDLE  MIL  MAX", -4.02)]
    } else {
        &[
            ("FCS", "CAS / DIRECT", -4.48),
            ("BATT    APU", "ON        READY", -4.36),
            ("CANOPY  LIGHTS", "", -4.25),
            ("ENG CRANK", "L   OFF   R", -4.13),
            ("PARK BRK", "", -4.02),
        ]
    };
    c.set_fill_style("#262a2e");
    c.fill_rect(0.0, 0.0, 200.0, 640.0);
    c.set_stroke_style("#555");
    c.stroke_rect(2.0, 2.0, 196.0, 636.0);
    c.set_fill_style("#e8e4d0");
    c.set_text_align("center");
    for &(t, s, z) in items {
        let y = (z + 4.25 + 0.31) / 0.62 * 640.0;
        c.set_font(&format!("bold 20px {FONT}"));
        c.fill_text(t, 100.0, y - 30.0);
        c.set_font(&format!("14px {FONT}"));
        c.fill_text(s, 100.0, y + 44.0);
    }
}

/// `capLamp(...)`'s `mk(on)`: the caption lamps' faces
const CAP: [(&str, &str, &str, &str); 4] = [
    ("fireL", "FIRE", "#ff2a14", "#240806"),
    ("fireR", "FIRE", "#ff2a14", "#240806"),
    ("mc", "MASTER|CAUTION", "#ffb020", "#1c1606"),
    ("apu", "APU|FIRE", "#ff2a14", "#240806"),
];
fn draw_cap_lamp(c: &mut Ctx2d, w: f64, h: f64, text: &str, on_css: &str, off_css: &str, on: bool) {
    c.set_fill_style(if on { on_css } else { off_css });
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
            h / 2.0 + (i as f64 - (n - 1.0) / 2.0) * h * 0.4 + h * (if l.len() > 1 { 0.13 } else { 0.17 }),
            if on { "#111" } else { "#5c5650" },
            m::round(h * (if l.len() > 1 { 0.34 } else { 0.5 })),
            "center",
        );
    }
}

// ------------------------------------------------------------------------------------------------ the DDIs

/// `osb(ctx, W, labels, sel)`: the page legends along the top edge, the selected one boxed
fn osb(c: &mut Ctx2d, w: f64, labels: &[&str], sel: &str) {
    c.set_font(&format!("bold 15px {FONT}"));
    c.set_text_align("center");
    let n = labels.len() as f64;
    for (i, l) in labels.iter().enumerate() {
        let x = w / 2.0 + (i as f64 - (n - 1.0) / 2.0) * (w * 0.19);
        c.set_fill_style(if *l == sel { BG } else { FG });
        if *l == sel {
            c.set_fill_style(FG);
            c.fill_rect(x - 24.0, 4.0, 48.0, 20.0);
            c.set_fill_style(BG);
        }
        c.fill_text(l, x, 19.0);
    }
}

fn page_rdr(c: &mut Ctx2d, w: f64, s: &JetPanel) {
    let (top, bot, l, r, rng) = (40.0, w - 30.0, 30.0, w - 30.0, s.radar_range);
    c.set_stroke_style(DIM);
    c.set_line_width(1.0);
    c.stroke_rect(l, top, r - l, bot - top);
    for i in 1..4 {
        let y = top + (bot - top) * i as f64 / 4.0;
        line(c, l, y, l + 10.0, y);
        line(c, r - 10.0, y, r, y);
    }
    for a in [-30.0, 0.0, 30.0] {
        let x = l + (r - l) * (a + 60.0) / 120.0;
        line(c, x, bot, x, bot - 8.0);
    }
    for k in &s.contacts {
        let x = l + (r - l) * clamp((deg(k.az) + 60.0) / 120.0, 0.0, 1.0);
        let y = bot - (bot - top) * clamp(k.range / rng, 0.0, 1.0);
        c.set_fill_style(if k.ship { CY } else { FG });
        if k.locked {
            c.set_stroke_style(AMB);
            c.set_line_width(2.0);
            c.stroke_rect(x - 11.0, y - 11.0, 22.0, 22.0);
            c.set_line_width(1.0);
        }
        if k.ship {
            c.fill_rect(x - 9.0, y - 3.0, 18.0, 6.0);
        } else {
            c.fill_rect(x - 5.0, y - 5.0, 10.0, 10.0);
        }
        c.set_fill_style(DIM);
        c.set_font(&format!("12px {FONT}"));
        c.set_text_align("center");
        c.fill_text(&k.alt, x, y + 18.0);
    }
    txt(c, &format!("RWS  {} KM", to_fixed(rng / 1000.0, 1)), l, w - 8.0, FG, 15.0, "left");
    txt(c, &format!("{} TGT", s.contacts.len()), r, w - 8.0, FG, 15.0, "right");
    if let Some(t) = &s.tgt {
        let lk = if t.lock { "LOCK" } else { "" };
        let msg = format!("{}  {} KM  {lk}", t.name, to_fixed(t.range / 1000.0, 2));
        txt(c, &msg, w / 2.0, top + 22.0, AMB, 14.0, "center");
    }
}

fn page_sms(c: &mut Ctx2d, w: f64, f: &JetFrame) {
    let (s, j) = (&f.s, &f.j);
    let (cx, cy, k) = (w / 2.0, w / 2.0 + 20.0, 26.0);
    c.set_stroke_style(FG);
    c.set_line_width(2.0);
    c.begin_path();
    c.move_to(cx, cy - 5.5 * k);
    c.line_to(cx + 0.9 * k, cy - 1.5 * k);
    c.line_to(cx + 5.5 * k, cy + 1.2 * k);
    c.line_to(cx + 5.5 * k, cy + 1.9 * k);
    c.line_to(cx + 1.2 * k, cy + 2.2 * k);
    c.line_to(cx + 2.8 * k, cy + 4.3 * k);
    c.line_to(cx, cy + 4.0 * k);
    c.line_to(cx - 2.8 * k, cy + 4.3 * k);
    c.line_to(cx - 1.2 * k, cy + 2.2 * k);
    c.line_to(cx - 5.5 * k, cy + 1.9 * k);
    c.line_to(cx - 5.5 * k, cy + 1.2 * k);
    c.line_to(cx - 0.9 * k, cy - 1.5 * k);
    c.close_path();
    c.stroke();
    let sel = s.mode.as_str();
    let has = |v: &[bool], i: usize| v.get(i).copied().unwrap_or(false);
    for (i, x) in [-5.9, 5.9].into_iter().enumerate() {
        let on = has(&j.aam, i);
        let col = if on { if sel == "AA" { WH } else { FG } } else { DIM };
        txt(c, if on { "9L" } else { "--" }, cx + x * k * 0.92, cy + 2.9 * k, col, 15.0, "center");
    }
    for (i, x) in [-3.9, -2.6, 2.6, 3.9].into_iter().enumerate() {
        let on = has(&j.bomb, i);
        let col = if on { if sel == "AG" { WH } else { FG } } else { DIM };
        txt(c, if on { "82" } else { "--" }, cx + x * k, cy + 2.9 * k + (i % 2) as f64 * 18.0, col, 15.0, "center");
    }
    txt(c, &format!("GUN {}", num(j.gun * 5.0)), cx, cy - 2.6 * k, FG, 16.0, "center");
    txt(c, if s.arm { "ARM" } else { "SAFE" }, 20.0, w - 12.0, if s.arm { AMB } else { FG }, 18.0, "left");
    let m_ = match sel {
        "NAV" => "NAV",
        "AA" => "A/A  AIM-9L",
        "AG" => "A/G  MK-82 CCIP",
        _ => "undefined",
    };
    txt(c, m_, w - 20.0, w - 12.0, FG, 15.0, "right");
}

fn page_fcs(c: &mut Ctx2d, w: f64, f: &JetFrame) {
    let (s, j) = (&f.s, &f.j);
    let sf = j.surf;
    let d = |v: f64| pad(num(m::round(deg(v))), 3, ' ');
    let cell = |c: &mut Ctx2d, label: &str, v: f64, x: f64, y: f64| {
        c.set_stroke_style(DIM);
        c.stroke_rect(x - 34.0, y - 20.0, 68.0, 28.0);
        txt(c, &d(v), x + 4.0, y + 2.0, FG, 18.0, "center");
        let left = x < w / 2.0;
        txt(c, label, if left { x + 44.0 } else { x - 44.0 }, y + 2.0, DIM, 13.0, if left { "left" } else { "right" });
    };
    let yl = [92.0, 146.0, 200.0, 254.0, 308.0];
    let (xl, xr) = (50.0, w - 50.0);
    cell(c, "LEF", sf.lef * 0.6, xl, yl[0]);
    cell(c, "LEF", sf.lef * 0.6, xr, yl[0]);
    cell(c, "TEF", sf.flap * 0.78, xl, yl[1]);
    cell(c, "TEF", sf.flap * 0.78, xr, yl[1]);
    cell(c, "AIL", sf.ail, xl, yl[2]);
    cell(c, "AIL", -sf.ail, xr, yl[2]);
    cell(c, "RUD", sf.rud, xl, yl[3]);
    cell(c, "RUD", sf.rud, xr, yl[3]);
    cell(c, "STAB", sf.stab + sf.ail * 0.2, xl, yl[4]);
    cell(c, "STAB", sf.stab - sf.ail * 0.2, xr, yl[4]);
    txt(c, "L", xl, 62.0, WH, 16.0, "center");
    txt(c, "R", xr, 62.0, WH, 16.0, "center");
    let cas = j.cas_active || (j.cas && j.on_ground);
    txt(c, if cas { "CAS" } else { "DIRECT" }, w / 2.0, 120.0, if j.cas { FG } else { AMB }, 22.0, "center");
    txt(c, if j.pa { "PA" } else { "UA" }, w / 2.0, 150.0, FG, 18.0, "center");
    if j.limiter {
        txt(c, "AOA LIM", w / 2.0, 180.0, AMB, 16.0, "center");
    }
    if !s.fcs_ok {
        txt(c, "FCS FAIL", w / 2.0, 220.0, RED, 18.0, "center");
    }
}

fn page_eng(c: &mut Ctx2d, w: f64, f: &JetFrame) {
    let (s, j) = (&f.s, &f.j);
    let row = |c: &mut Ctx2d, label: &str, a: String, b: String, y: f64| {
        txt(c, label, w / 2.0, y, DIM, 14.0, "center");
        txt(c, &a, w / 2.0 - 70.0, y, FG, 20.0, "right");
        txt(c, &b, w / 2.0 + 70.0, y, FG, 20.0, "left");
    };
    let (l, r) = (j.eng[0], j.eng[1]);
    txt(c, "L", w / 2.0 - 100.0, 60.0, WH, 16.0, "center");
    txt(c, "R", w / 2.0 + 100.0, 60.0, WH, 16.0, "center");
    let rn = |x: f64| num(m::round(x));
    row(c, "RPM %", rn(l.n * 100.0), rn(r.n * 100.0), 95.0);
    row(c, "EGT C", rn(l.egt), rn(r.egt), 130.0);
    row(c, "FF PPH", num(m::round(l.ff * 7937.0 / 10.0) * 10.0), num(m::round(r.ff * 7937.0 / 10.0) * 10.0), 165.0);
    row(c, "NOZ %", rn(l.nozzle * 100.0), rn(r.nozzle * 100.0), 200.0);
    row(c, "OIL PSI", rn(l.oil), rn(r.oil), 235.0);
    row(c, "THRUST KN", to_fixed(l.thrust / 1000.0, 0), to_fixed(r.thrust / 1000.0, 0), 270.0);
    let col = if j.fuel * LB < s.bingo { AMB } else { FG };
    txt(c, &format!("FUEL {} LB", num(m::round(j.fuel * LB / 10.0) * 10.0)), w / 2.0, 315.0, col, 20.0, "center");
    txt(c, &format!("GW {}K LB", num(m::round(j.mass * LB / 100.0) / 10.0)), w / 2.0, 342.0, DIM, 15.0, "center");
}

fn page_chk(c: &mut Ctx2d, w: f64, f: &JetFrame) {
    let (s, j) = (&f.s, &f.j);
    let ground = j.on_ground || j.cat.is_some();
    let a = deg(j.alpha);
    txt(c, if ground { "TAKEOFF CHECKLIST" } else { "LANDING CHECKLIST" }, w / 2.0, 62.0, WH, 18.0, "center");
    let flaps = ["AUTO", "HALF", "FULL"].get(j.flap_sel).copied().unwrap_or("undefined").to_string();
    let fuel100 = num(m::round(j.fuel * LB / 100.0) * 100.0);
    let brake_out = j.surf.brake > 0.05;
    let rows: Vec<(&str, String, bool)> = if ground {
        vec![
            ("CANOPY", (if j.canopy_cmd { "OPEN" } else { "CLOSED" }).into(), !j.canopy_cmd && j.canopy < 0.02),
            ("FLAPS", flaps, j.flap_sel > 0),
            ("TRIM", "T/O".into(), true),
            ("SPD BRK", (if brake_out { "OUT" } else { "IN" }).into(), j.surf.brake <= 0.05),
            ("L BAR", (if j.launch_bar { "DOWN" } else { "UP" }).into(), j.cat.is_some() || !j.launch_bar),
            ("HOOK", (if j.hook_cmd { "DOWN" } else { "UP" }).into(), !j.hook_cmd),
            ("PARK BRK", (if s.pbrake { "SET" } else { "OFF" }).into(), !s.pbrake || j.cat.is_none()),
            ("FCS", (if j.cas { "CAS" } else { "DIRECT" }).into(), j.cas),
            ("FUEL", fuel100, j.fuel * LB > s.bingo),
        ]
    } else {
        let gear = if j.gear > 0.99 {
            "DOWN"
        } else if j.gear > 0.01 {
            "TRANSIT"
        } else {
            "UP"
        };
        vec![
            ("GEAR", gear.into(), j.gear > 0.99),
            ("FLAPS", flaps, j.flap_sel == 2),
            ("HOOK", (if j.hook_cmd { "DOWN" } else { "UP" }).into(), j.hook_cmd),
            ("SPD BRK", (if brake_out { "OUT" } else { "IN" }).into(), j.surf.brake <= 0.05),
            ("L BAR", (if j.launch_bar { "DOWN" } else { "UP" }).into(), !j.launch_bar),
            ("MASTER ARM", (if s.arm { "ARM" } else { "SAFE" }).into(), !s.arm),
            ("AOA", to_fixed(a, 1), if j.pa { (a - 8.1).abs() < 0.7 } else { true }),
            ("FUEL", fuel100, j.fuel * LB > 800.0),
        ]
    };
    for (i, (k, v, good)) in rows.iter().enumerate() {
        let y = 100.0 + i as f64 * 25.0;
        txt(c, k, 40.0, y, FG, 16.0, "left");
        txt(c, v, w - 70.0, y, if *good { FG } else { AMB }, 16.0, "right");
        if *good {
            txt(c, "\u{2713}", w - 40.0, y, FG, 16.0, "center");
        } else if f.now % 700.0 < 450.0 {
            c.set_stroke_style(AMB);
            c.set_line_width(1.5);
            c.stroke_rect(w - 160.0, y - 17.0, 140.0, 22.0);
        }
    }
}

/// `drawDDI(d, side, S, J)`
fn draw_ddi(c: &mut Ctx2d, w: f64, left: bool, f: &JetFrame, dice: &[f64]) {
    let s = &f.s;
    c.set_fill_style(if s.power { BG } else { "#030404" });
    c.fill_rect(0.0, 0.0, w, w);
    if !s.power {
        return;
    }
    if s.flicker && dice.first().copied().expect("a dice") < 0.5 {
        txt(c, "NO VIDEO", w / 2.0, w / 2.0, DIM, 18.0, "center");
        return;
    }
    let page = if left { f.page_l } else { f.page_r };
    match page {
        "RDR" => page_rdr(c, w, s),
        "SMS" => page_sms(c, w, f),
        "FCS" => page_fcs(c, w, f),
        "ENG" => page_eng(c, w, f),
        _ => page_chk(c, w, f),
    }
    osb(c, w, &PAGES, page);
    // the Hornet's caution messages come up on the left DDI over whatever page it shows
    if left && !s.ddi_cautions.is_empty() {
        let l = &s.ddi_cautions;
        let n = l.len().min(4);
        let h = 18.0 + (n as f64 / 2.0).ceil() * 20.0;
        c.set_fill_style(BG);
        c.fill_rect(0.0, w - h - 4.0, w, h + 4.0);
        c.set_stroke_style(FG);
        c.set_line_width(1.5);
        c.stroke_rect(6.0, w - h - 2.0, w - 12.0, h);
        for (i, t) in l.iter().take(n).enumerate() {
            txt(c, t, 18.0 + (i % 2) as f64 * (w / 2.0 - 6.0), w - h + 15.0 + (i / 2) as f64 * 20.0, AMB, 16.0, "left");
        }
    }
}

// ------------------------------------------------------------------------------------------------ HI, EFD, standby

/// `drawMap(S, J)`: the HI; `world` is `S.drawMap(c, scale)` (the moving map, drawn in the world's frame)
fn draw_map(c: &mut Ctx2d, f: &JetFrame, world: Option<WorldMap>) {
    let (s, j) = (&f.s, &f.j);
    let w = 380.0;
    let hd = j.heading();
    let up = if f.map_track { hd } else { 0.0 };
    let (cx, cy, r) = (w / 2.0, w / 2.0 + 8.0, w * 0.4);
    c.set_fill_style("#000");
    c.fill_rect(0.0, 0.0, w, w);
    if !s.power {
        return;
    }
    let scale = w / (1600.0 / f.map_zoom);
    c.save();
    c.translate(cx, cy);
    c.rotate(-up);
    c.scale(scale, scale);
    c.translate(-j.pos.x, -j.pos.z);
    if let Some(dm) = world {
        dm(c, scale);
    }
    c.restore();
    let (sy, sy2) = ("#f2f2e8", "#ffd860");
    let rel = |b: f64| b - up - PI / 2.0;
    c.set_stroke_style(sy);
    c.set_line_width(2.0);
    c.begin_path();
    c.arc(cx, cy, r, 0.0, 6.283);
    c.stroke();
    let mut a = 0;
    while a < 360 {
        let af = a as f64;
        let t = rel(af * PI / 180.0);
        let l = if a % 30 != 0 { 7.0 } else { 14.0 };
        c.begin_path();
        c.move_to(cx + m::cos(t) * r, cy + m::sin(t) * r);
        c.line_to(cx + m::cos(t) * (r - l), cy + m::sin(t) * (r - l));
        c.stroke();
        if a % 30 == 0 {
            let lab = match a {
                0 => "N".to_string(),
                90 => "E".to_string(),
                180 => "S".to_string(),
                270 => "W".to_string(),
                _ => num(af / 10.0),
            };
            txt(c, &lab, cx + m::cos(t) * (r - 26.0), cy + m::sin(t) * (r - 26.0) + 6.0, sy, 15.0, "center");
        }
        a += 10;
    }
    if let Some(wp) = &s.wpt {
        let t = rel(wp.brg);
        c.set_line_dash(&[8.0, 6.0]);
        c.set_stroke_style(sy2);
        c.set_line_width(2.0);
        c.begin_path();
        c.move_to(cx, cy);
        c.line_to(cx + m::cos(t) * r, cy + m::sin(t) * r);
        c.stroke();
        c.set_line_dash(&[]);
        let name = String::from_utf16_lossy(&wp.name.encode_utf16().take(9).collect::<Vec<u16>>());
        txt(c, &format!("{name} {}", to_fixed(wp.dist / 1852.0, 1)), w - 8.0, w - 10.0, sy2, 14.0, "right");
    }
    if let Some(cv) = &s.carrier {
        let t = rel(cv.brg);
        c.set_stroke_style("#7fe8ff");
        c.set_fill_style("#7fe8ff");
        c.set_line_width(3.0);
        c.begin_path();
        c.move_to(cx - m::cos(t) * (r - 4.0), cy - m::sin(t) * (r - 4.0));
        c.line_to(cx - m::cos(t) * (r - 22.0), cy - m::sin(t) * (r - 22.0));
        c.stroke();
        let (hx, hy) = (cx + m::cos(t) * (r - 4.0), cy + m::sin(t) * (r - 4.0));
        let (px, py) = (-m::sin(t), m::cos(t));
        c.begin_path();
        c.move_to(hx, hy);
        c.line_to(hx - m::cos(t) * 20.0 + px * 8.0, hy - m::sin(t) * 20.0 + py * 8.0);
        c.line_to(hx - m::cos(t) * 20.0 - px * 8.0, hy - m::sin(t) * 20.0 - py * 8.0);
        c.fill();
        let b = pad(num(m::round((deg(cv.brg) + 360.0) % 360.0)), 3, '0');
        txt(c, &format!("TCN {b} {}", to_fixed(cv.dist / 1852.0, 1)), 8.0, w - 10.0, "#7fe8ff", 14.0, "left");
    }
    c.save();
    c.translate(cx, cy);
    c.rotate(hd - up);
    c.set_stroke_style(sy);
    c.set_line_width(3.0);
    c.begin_path();
    c.move_to(0.0, -14.0);
    c.line_to(0.0, 12.0);
    c.move_to(-11.0, -2.0);
    c.line_to(11.0, -2.0);
    c.move_to(-5.0, 10.0);
    c.line_to(5.0, 10.0);
    c.stroke();
    c.restore();
    c.set_fill_style("#000");
    c.fill_rect(cx - 26.0, 30.0, 52.0, 24.0);
    c.set_stroke_style(sy);
    c.set_line_width(1.5);
    c.stroke_rect(cx - 26.0, 30.0, 52.0, 24.0);
    txt(c, &pad(num(m::round((deg(hd) + 360.0) % 360.0)), 3, '0'), cx, 49.0, sy, 18.0, "center");
    txt(c, if f.map_track { "HDG UP" } else { "N UP" }, 8.0, 48.0, sy, 13.0, "left");
    txt(c, &format!("{} NM", to_fixed(800.0 / f.map_zoom / 1852.0, 2)), w - 8.0, 48.0, sy, 13.0, "right");
    osb(c, w, &["N/T", "SCL+", "SCL-"], "");
}

/// `drawIFEI(S, J)`: the EFD
fn draw_efd(c: &mut Ctx2d, f: &JetFrame) {
    let (s, j) = (&f.s, &f.j);
    let (w, h) = (336.0, 192.0);
    c.set_fill_style("#8e9a86");
    c.fill_rect(0.0, 0.0, w, h);
    c.set_fill_style("#9fab96");
    c.fill_rect(6.0, 6.0, w - 12.0, h - 12.0);
    let (l, r) = (j.eng[0], j.eng[1]);
    let (col, lc) = ("#11160f", "#3b4436");
    let row = |c: &mut Ctx2d, lab: &str, a: f64, b: f64, y: f64| {
        txt(c, &num(a), 96.0, y, col, 23.0, "right");
        txt(c, lab, 132.0, y - 2.0, lc, 13.0, "center");
        txt(c, &num(b), 212.0, y, col, 23.0, "right");
    };
    if s.batt_power {
        row(c, "RPM", m::round(l.n * 100.0), m::round(r.n * 100.0), 34.0);
        row(c, "TEMP", m::round(l.egt), m::round(r.egt), 64.0);
        row(c, "FF", m::round(l.ff * 79.4), m::round(r.ff * 79.4), 94.0);
        row(c, "NOZ", m::round(l.nozzle * 100.0), m::round(r.nozzle * 100.0), 124.0);
        row(c, "OIL", m::round(l.oil), m::round(r.oil), 154.0);
        let lb = m::round(j.fuel * LB / 10.0) * 10.0;
        let low = lb < s.bingo && f.now % 800.0 < 500.0;
        let below = lb < s.bingo;
        if !below || low {
            txt(c, &num(lb), w - 12.0, 40.0, col, 24.0, "right");
        }
        txt(c, "TOTAL", w - 12.0, 60.0, lc, 12.0, "right");
        txt(c, &num(s.bingo), w - 12.0, 112.0, col, 20.0, "right");
        txt(c, "BINGO", w - 12.0, 130.0, lc, 12.0, "right");
    }
    c.set_stroke_style("#59644f");
    c.set_line_width(2.0);
    c.begin_path();
    c.move_to(222.0, 14.0);
    c.line_to(222.0, h - 14.0);
    c.stroke();
}

/// the standby instruments' `needle(c, cx, cy, r, a, col = '#fff', w = 3)`
#[allow(clippy::too_many_arguments)]
fn sneedle(c: &mut Ctx2d, cx: f64, cy: f64, r: f64, a: f64, col: &str, w: f64) {
    c.set_stroke_style(col);
    c.set_line_width(w);
    c.begin_path();
    c.move_to(cx, cy);
    c.line_to(cx + m::sin(a) * r, cy - m::cos(a) * r);
    c.stroke();
}
/// the standby instruments' `dialFace(c, cx, cy, r, n, labels)`
fn sface(c: &mut Ctx2d, cx: f64, cy: f64, r: f64, n: usize, labels: &[&str]) {
    c.set_fill_style("#0c0d0e");
    c.begin_path();
    c.arc(cx, cy, r, 0.0, 6.283);
    c.fill();
    c.set_stroke_style("#ddd");
    c.set_line_width(2.0);
    for i in 0..n {
        let a = i as f64 / n as f64 * 6.283;
        c.begin_path();
        c.move_to(cx + m::sin(a) * r * 0.82, cy - m::cos(a) * r * 0.82);
        c.line_to(cx + m::sin(a) * r * 0.95, cy - m::cos(a) * r * 0.95);
        c.stroke();
    }
    let ln = labels.len() as f64;
    for (i, t) in labels.iter().enumerate() {
        let a = i as f64 / ln * 6.283;
        txt(c, t, cx + m::sin(a) * r * 0.62, cy - m::cos(a) * r * 0.62 + 5.0, "#ddd", 13.0, "center");
    }
}

/// `drawStby(S, J)`: airspeed, attitude, altimeter, vertical speed
fn draw_stby(c: &mut Ctx2d, f: &JetFrame) {
    let j = &f.j;
    let w = 300.0;
    c.set_fill_style("#1a1c1e");
    c.fill_rect(0.0, 0.0, w, w);
    let r = 66.0;
    let kt = j.eas * KT;
    sface(c, 75.0, 75.0, r, 20, &["0", "100", "200", "300", "400", "500", "600", "700"]);
    sneedle(c, 75.0, 75.0, r * 0.85, clamp(kt, 0.0, 800.0) / 800.0 * 6.283, "#fff", 3.0);
    txt(c, "KNOTS", 75.0, 108.0, "#aaa", 11.0, "center");
    {
        let (pitch, roll) = j.attitude();
        c.save();
        c.begin_path();
        c.arc(225.0, 75.0, r, 0.0, 6.283);
        c.clip();
        c.translate(225.0, 75.0);
        c.rotate(-roll);
        let off = clamp(deg(pitch), -90.0, 90.0) * 2.2;
        c.set_fill_style("#3c78c8");
        c.fill_rect(-120.0, -260.0 + off, 240.0, 260.0);
        c.set_fill_style("#6a4626");
        c.fill_rect(-120.0, off, 240.0, 260.0);
        c.set_stroke_style("#fff");
        c.set_line_width(2.0);
        c.begin_path();
        c.move_to(-90.0, off);
        c.line_to(90.0, off);
        c.stroke();
        for p in [-20.0, -10.0, 10.0, 20.0] {
            c.begin_path();
            c.move_to(-18.0, off - p * 2.2);
            c.line_to(18.0, off - p * 2.2);
            c.stroke();
        }
        c.restore();
        c.set_stroke_style("#ffd040");
        c.set_line_width(4.0);
        c.begin_path();
        c.move_to(190.0, 75.0);
        c.line_to(215.0, 75.0);
        c.line_to(225.0, 84.0);
        c.line_to(235.0, 75.0);
        c.line_to(260.0, 75.0);
        c.stroke();
    }
    let ft = j.pos.y * FT;
    sface(c, 75.0, 225.0, r, 10, &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]);
    sneedle(c, 75.0, 225.0, r * 0.85, (ft % 1000.0) / 1000.0 * 6.283, "#fff", 3.0);
    sneedle(c, 75.0, 225.0, r * 0.5, (ft % 10000.0) / 10000.0 * 6.283, "#ccc", 5.0);
    txt(c, &pad(num(m::round(ft)), 5, ' '), 75.0, 262.0, "#fff", 14.0, "center");
    let vs = j.vel.y * FT * 60.0 / 1000.0;
    sface(c, 225.0, 225.0, r, 12, &["0", "1", "2", "4", "6", "", "6", "4", "2", "1"]);
    let a = -PI / 2.0 + clamp(vs, -6.0, 6.0) / 6.0 * PI * 0.9 + PI / 2.0 - PI / 2.0;
    sneedle(c, 225.0, 225.0, r * 0.85, a, "#fff", 3.0);
    txt(c, "VSI", 225.0, 262.0, "#aaa", 11.0, "center");
}

/// the caution light panel's legends (3 x 4)
const CAUTS: [&str; 12] =
    ["CK SEAT", "APU ACC", "BATT SW", "FCS HOT", "GEN TIE", "", "FUEL LO", "FCES", "", "L GEN", "R GEN", ""];

/// `drawCaut(S)`
fn draw_caut(c: &mut Ctx2d, s: &JetPanel) {
    c.set_fill_style("#0a0b0c");
    c.fill_rect(0.0, 0.0, 200.0, 260.0);
    for (i, t) in CAUTS.iter().enumerate() {
        let x = (i % 3) as f64 * 66.0 + 3.0;
        let y = (i / 3) as f64 * 64.0 + 3.0;
        let on = !t.is_empty() && s.caut_lights.iter().any(|l| l == t);
        c.set_fill_style(if on { "#f0a418" } else { "#1c1a16" });
        c.fill_rect(x, y, 62.0, 60.0);
        if !t.is_empty() {
            let ws: Vec<&str> = t.split(' ').collect();
            let n = ws.len() as f64;
            for (jj, w) in ws.iter().enumerate() {
                let yy = y + 34.0 + (jj as f64 - (n - 1.0) / 2.0) * 17.0;
                txt(c, w, x + 31.0, yy, if on { "#1a1000" } else { "#4a463c" }, 14.0, "center");
            }
        }
    }
}

/// `drawGearLights(J, S)`
fn draw_gear_lights(c: &mut Ctx2d, f: &JetFrame) {
    let (s, j) = (&f.s, &f.j);
    c.set_fill_style("#0a0b0c");
    c.fill_rect(0.0, 0.0, 160.0, 120.0);
    let bp = s.batt_power;
    let down = bp && j.gear > 0.99;
    for (i, t) in ["NOSE", "LEFT", "RIGHT"].iter().enumerate() {
        let x = i as f64 * 52.0;
        c.set_fill_style(if down { "#30d040" } else { "#1b1d1b" });
        c.fill_rect(4.0 + x, 6.0, 48.0, 44.0);
        txt(c, t, 28.0 + x, 34.0, if down { "#041" } else { "#444" }, 12.0, "center");
    }
    let fl = if bp { j.surf.flap } else { 0.0 };
    let sel = [0.0, 0.5, 1.0].get(j.flap_sel).copied();
    let lights = [("HALF", fl > 0.3 && fl < 0.7), ("FULL", fl > 0.9), ("FLAPS", fl > 0.05 && Some(j.surf.flap) != sel)];
    for (i, (t, on)) in lights.iter().enumerate() {
        let x = i as f64 * 52.0;
        c.set_fill_style(if *on { if i == 2 { "#e8a010" } else { "#30d040" } } else { "#1b1d1b" });
        c.fill_rect(4.0 + x, 62.0, 48.0, 44.0);
        txt(c, t, 28.0 + x, 90.0, if *on { "#041" } else { "#444" }, 12.0, "center");
    }
}

/// `drawUFC(S, J)`
fn draw_ufc(c: &mut Ctx2d, s: &JetPanel) {
    let (g, pw) = ("#6dff7c", s.power);
    c.set_fill_style("#1a1d20");
    c.fill_rect(0.0, 0.0, 400.0, 220.0);
    for (i, t) in ["A/P", "IFF", "TCN", "ILS", "D/L", "BCN", "ON/OFF"].iter().enumerate() {
        let x = i as f64 * 55.0;
        c.set_fill_style("#2f3438");
        c.fill_rect(8.0 + x, 6.0, 50.0, 24.0);
        txt(c, t, 33.0 + x, 23.0, "#d8d8d0", 12.0, "center");
    }
    c.set_fill_style("#04100a");
    c.fill_rect(10.0, 36.0, 236.0, 40.0);
    if pw {
        let t = match s.ufc.as_deref().filter(|u| !u.is_empty()) {
            Some(u) => u.to_string(),
            None => format!("{}  {}", s.mode, if s.arm { "ARM" } else { "SAFE" }),
        };
        txt(c, &t, 128.0, 64.0, g, 22.0, "center");
    }
    for i in 0..5 {
        let y = 36.0 + i as f64 * 30.0;
        c.set_fill_style("#2f3438");
        c.fill_rect(254.0, y + 2.0, 20.0, 24.0);
        c.set_fill_style("#04100a");
        c.fill_rect(278.0, y, 114.0, 28.0);
        if let Some(o) = s.ufc_opt.get(i).filter(|o| pw && !o.is_empty()) {
            txt(c, o, 284.0, y + 21.0, g, 16.0, "left");
        }
    }
    for (i, k) in "123456789C0E".chars().enumerate() {
        let x = 22.0 + (i % 3) as f64 * 60.0;
        let y = 84.0 + (i / 3) as f64 * 33.0;
        c.set_fill_style("#2f3438");
        c.fill_rect(x, y, 52.0, 28.0);
        let t = match k {
            'C' => "CLR".to_string(),
            'E' => "ENT".to_string(),
            _ => k.to_string(),
        };
        txt(c, &t, x + 26.0, y + 20.0, "#e8e8e0", if k > '9' { 13.0 } else { 17.0 }, "center");
    }
    c.set_fill_style("#04100a");
    c.fill_rect(200.0, 190.0, 40.0, 26.0);
    c.fill_rect(352.0, 190.0, 40.0, 26.0);
    if pw {
        txt(c, "15", 220.0, 210.0, g, 16.0, "center");
        txt(c, "G", 372.0, 210.0, g, 16.0, "center");
    }
    txt(c, "COMM 1", 220.0, 184.0, "#9a9890", 10.0, "center");
    txt(c, "COMM 2", 372.0, 184.0, "#9a9890", 10.0, "center");
}

/// `lampAt(c, x, y, w, h, label, on, col, off, fs = 20)`
#[allow(clippy::too_many_arguments)]
fn lamp_at(c: &mut Ctx2d, x: f64, y: f64, w: f64, h: f64, label: &str, on: bool, col: &str, off: &str, fs: f64) {
    c.set_fill_style(if on { col } else { off });
    c.fill_rect(x, y, w, h);
    c.set_stroke_style("#000");
    c.set_line_width(3.0);
    c.stroke_rect(x, y, w, h);
    txt(c, label, x + w / 2.0, y + h / 2.0 + fs * 0.36, if on { "#111" } else { "#5a5d56" }, fs, "center");
}

/// `drawThreat(S)`: the threat lights and the ALE-39 counters
fn draw_threat(c: &mut Ctx2d, f: &JetFrame) {
    let s = &f.s;
    let [_lk, _ln, lz, pw, sam, aaa, ai] = threat_lights(s, f.now);
    c.set_fill_style("#0d0f11");
    c.fill_rect(0.0, 0.0, 200.0, 200.0);
    lamp_at(c, 4.0, 4.0, 94.0, 40.0, "SAM", sam, "#ff3020", "#220806", 20.0);
    lamp_at(c, 102.0, 4.0, 94.0, 40.0, "AAA", aaa, "#ff3020", "#220806", 20.0);
    lamp_at(c, 4.0, 48.0, 94.0, 40.0, "AI", ai, "#ff3020", "#220806", 20.0);
    lamp_at(c, 102.0, 48.0, 94.0, 40.0, "CW", lz, "#ffb020", "#1c1606", 20.0);
    let disp = pw && s.cm.is_some_and(|d| d.2 > 0);
    lamp_at(c, 4.0, 92.0, 192.0, 30.0, "DISP", disp, "#40e050", "#081a0a", 18.0);
    c.set_fill_style("#05060a");
    c.fill_rect(4.0, 128.0, 192.0, 68.0);
    c.set_stroke_style("#3c4440");
    c.set_line_width(2.0);
    c.stroke_rect(4.0, 128.0, 192.0, 68.0);
    txt(c, "ALE-39", 100.0, 146.0, "#9a9890", 13.0, "center");
    if let Some((fl, ch, _)) = s.cm
        && pw
    {
        let col = |v: f64| if v != 0.0 && !v.is_nan() { "#ffb040" } else { "#ff6030" };
        txt(c, &format!("F {}", pad(num(fl), 2, '0')), 52.0, 184.0, col(fl), 28.0, "center");
        txt(c, &format!("C {}", pad(num(ch), 2, '0')), 148.0, 184.0, col(ch), 28.0, "center");
    }
}

/// `drawAdv(S, J)`: the left advisory lights
fn draw_adv(c: &mut Ctx2d, f: &JetFrame) {
    let [_pw, sb, red, grn] = adv_lights(&f.s, &f.j);
    c.set_fill_style("#0d0f11");
    c.fill_rect(0.0, 0.0, 340.0, 200.0);
    let l = [
        ("L BLEED", false, "#ff3020", "#220806"),
        ("R BLEED", false, "#ff3020", "#220806"),
        ("SPD BRK", sb, "#40e050", "#081a0a"),
        ("STBY", false, "#ffb020", "#1c1606"),
        ("L BAR", red, "#ff3020", "#220806"),
        ("L BAR", grn, "#40e050", "#081a0a"),
        ("REC", false, "#40e050", "#081a0a"),
        ("XMIT", false, "#40e050", "#081a0a"),
    ];
    for (i, (t, on, col, off)) in l.iter().enumerate() {
        lamp_at(c, 4.0 + (i % 4) as f64 * 83.0, 8.0 + (i / 4) as f64 * 96.0, 79.0, 88.0, t, *on, col, off, 18.0);
    }
}

// ------------------------------------------------------------------------------------------------ the HUD

const HUD_Z: f64 = -5.1;
const HUD_CY: f64 = 1.0;
const HUD_HW: f64 = 0.15;
const HUD_HH: f64 = 0.135;
const HUD_W: f64 = 600.0;
const HUD_H: f64 = 540.0;

/// `projLocal(d)`: from the build-frame eye `E0` onto the combiner
fn proj_local(d: Vector3) -> Option<[f64; 2]> {
    if d.z > -1e-4 {
        return None;
    }
    let e0 = Vector3::new(0.0, 0.98, -4.35);
    let t = (HUD_Z - e0.z) / d.z;
    let x = e0.x + d.x * t;
    let y = e0.y + d.y * t - HUD_CY;
    Some([HUD_W / 2.0 + x / HUD_HW * HUD_W / 2.0, HUD_H / 2.0 - y / HUD_HH * HUD_H / 2.0])
}
fn proj_world_dir(f: &JetFrame, dw: Vector3) -> Option<[f64; 2]> {
    proj_local(dw.apply_quaternion(f.iq))
}
/// `projWorldPt(J, p)`, with the scratch `_v` as it is left (the off-glass target cue reads it)
fn proj_world_pt(f: &JetFrame, p: Vector3) -> (Option<[f64; 2]>, Vector3) {
    let v = p.sub(f.eye).apply_quaternion(f.iq);
    if v.z > -0.5 {
        return (None, v);
    }
    let v = v.normalize();
    (proj_local(v), v)
}
fn on_glass(p: Option<[f64; 2]>) -> Option<[f64; 2]> {
    p.filter(|p| p[0] > 4.0 && p[0] < HUD_W - 4.0 && p[1] > 4.0 && p[1] < HUD_H - 4.0)
}

/// `drawHUD(J, S)`
fn draw_hud(c: &mut Ctx2d, f: &JetFrame, dice: &[f64]) {
    let (s, j) = (&f.s, &f.j);
    let (w, h) = (HUD_W, HUD_H);
    c.clear_rect(0.0, 0.0, w, h);
    if !s.power {
        return;
    }
    if s.flicker && dice.first().copied().expect("a dice") < 0.35 {
        return;
    }
    c.save();
    c.set_stroke_style(GRN);
    c.set_fill_style(GRN);
    c.set_line_width(3.0);
    c.set_font(&format!("bold 20px {FONT}"));
    c.set_shadow_color("rgba(80,255,110,.8)");
    c.set_shadow_blur(4.0);
    let tt = |c: &mut Ctx2d, t: &str, x: f64, y: f64, al: &str, sz: f64| {
        c.set_font(&format!("bold {}px {FONT}", num(m::round(sz * 1.2))));
        c.set_text_align(al);
        c.fill_text(t, x, y);
    };
    // waterline (boresight) and the flight path marker
    if let Some([x, y]) = proj_local(Vector3::new(0.0, 0.0, -1.0)) {
        line(c, x - 18.0, y, x - 8.0, y);
        line(c, x - 8.0, y, x - 4.0, y + 6.0);
        line(c, x - 4.0, y + 6.0, x, y);
        line(c, x, y, x + 4.0, y + 6.0);
        line(c, x + 4.0, y + 6.0, x + 8.0, y);
        line(c, x + 8.0, y, x + 18.0, y);
    }
    let mut fpm = None;
    if j.tas > 8.0
        && let Some(p) = proj_world_dir(f, j.vel.normalize())
    {
        fpm = Some([clamp(p[0], 20.0, w - 20.0), clamp(p[1], 20.0, h - 20.0)]);
    }
    let (fx, fy) = match fpm {
        Some([x, y]) => (x, y),
        None => (w / 2.0, h / 2.0),
    };
    // pitch ladder: conformal, every 5 degrees, centred on the flight path's heading
    let hv = m::atan2(j.vel.x, -j.vel.z);
    let vh = if j.tas > 8.0 { hv } else { j.heading() };
    let mut k = -90;
    while k <= 90 {
        let e = k as f64 * PI / 180.0;
        let mk = |dpsi: f64| {
            proj_world_dir(f, Vector3::new(m::sin(vh + dpsi) * m::cos(e), m::sin(e), -m::cos(vh + dpsi) * m::cos(e)))
        };
        let half = if k == 0 { 0.2 } else { 0.075 };
        let gap = if k == 0 { 0.035 } else { 0.025 };
        if let (Some(a0), Some(a1), Some(b0), Some(b1)) = (mk(-half), mk(-gap), mk(gap), mk(half))
            && !(m::max(a0[1], b1[1]) < -40.0 || m::min(a0[1], b1[1]) > h + 40.0)
        {
            c.set_line_dash(if k < 0 { &[8.0, 6.0] } else { &[] });
            line(c, a0[0], a0[1], a1[0], a1[1]);
            line(c, b0[0], b0[1], b1[0], b1[1]);
            c.set_line_dash(&[]);
            if k != 0 {
                let nx = b1[1] - a0[1];
                let ny = -(b1[0] - a0[0]);
                let nl0 = m::hypot2(nx, ny);
                let nl = if nl0 != 0.0 && !nl0.is_nan() { nl0 } else { 1.0 };
                let tk = (if k > 0 { 9.0 } else { -9.0 }) / nl;
                line(c, a0[0], a0[1], a0[0] - nx * tk, a0[1] - ny * tk);
                line(c, b1[0], b1[1], b1[0] - nx * tk, b1[1] - ny * tk);
                let lab = num((k as f64).abs());
                tt(c, &lab, a0[0] - 16.0, a0[1] + 6.0, "right", 14.0);
                tt(c, &lab, b1[0] + 16.0, b1[1] + 6.0, "left", 14.0);
            }
        }
        k += 5;
    }
    // flight path marker
    c.begin_path();
    c.arc(fx, fy, 8.0, 0.0, 6.283);
    c.stroke();
    line(c, fx - 8.0, fy, fx - 22.0, fy);
    line(c, fx + 8.0, fy, fx + 22.0, fy);
    line(c, fx, fy - 8.0, fx, fy - 16.0);
    if j.pa && j.tas > 8.0 {
        let bx = fx - 30.0;
        let a = deg(j.alpha);
        let by = fy + (a - 8.1) * 9.0;
        line(c, bx, by - 18.0, bx, by + 18.0);
        line(c, bx, by - 18.0, bx + 6.0, by - 18.0);
        line(c, bx, by + 18.0, bx + 6.0, by + 18.0);
        line(c, bx - 6.0, by, bx, by);
    }
    // speed box (left), altitude box (right), heading tape (top)
    let bx = |c: &mut Ctx2d, x: f64, y: f64, bw: f64, bh: f64, t: &str| {
        c.stroke_rect(x - bw / 2.0, y - bh / 2.0, bw, bh);
        tt(c, t, x, y + 7.0, "center", 20.0);
    };
    bx(c, 70.0, h / 2.0 - 30.0, 82.0, 30.0, &num(m::round(j.eas * KT)));
    let ftv = j.pos.y * FT;
    let aglft = s.agl * FT;
    let alt = if aglft < 1500.0 && s.agl < 400.0 {
        format!("{}R", num(m::round(aglft / 10.0) * 10.0))
    } else {
        num(m::round(ftv / 10.0) * 10.0)
    };
    bx(c, w - 76.0, h / 2.0 - 30.0, 92.0, 30.0, &alt);
    tt(c, &format!("M {}", to_fixed(j.mach, 2)), 70.0, h / 2.0 + 10.0, "center", 15.0);
    tt(c, &format!("G {}", to_fixed(j.nz, 1)), 70.0, h / 2.0 + 30.0, "center", 15.0);
    tt(c, &format!("\u{3b1} {}", to_fixed(deg(j.alpha), 1)), 70.0, h / 2.0 - 62.0, "center", 15.0);
    if let Some(nm) = j.nz_max
        && nm > 4.0
    {
        tt(c, &to_fixed(nm, 1), 70.0, h / 2.0 + 50.0, "center", 14.0);
    }
    let vs = format!("{}{}", if j.vel.y >= 0.0 { "+" } else { "" }, num(m::round(j.vel.y * FT * 60.0)));
    tt(c, &vs, w - 76.0, h / 2.0 + 10.0, "center", 14.0);
    {
        let hd = (deg(j.heading()) + 360.0) % 360.0;
        let (cx, y) = (w / 2.0, 36.0);
        let mut a = ((hd - 12.0) / 5.0).ceil() * 5.0;
        while a <= hd + 12.0 {
            let x = cx + (a - hd) * 13.0;
            line(c, x, y, x, y + (if a % 10.0 != 0.0 { 6.0 } else { 11.0 }));
            if a % 10.0 == 0.0 {
                let t = pad(num(m::to_int32(((a + 360.0) % 360.0) / 10.0) as f64), 2, '0');
                tt(c, &t, x, y - 4.0, "center", 14.0);
            }
            a += 5.0;
        }
        line(c, cx, y + 14.0, cx - 6.0, y + 22.0);
        line(c, cx, y + 14.0, cx + 6.0, y + 22.0);
    }
    // carrier: ship symbol, range, in PA the ICLS needles
    if let Some(cv) = &s.carrier {
        if let Some(p) = on_glass(proj_world_pt(f, cv.pos).0) {
            c.stroke_rect(p[0] - 10.0, p[1] - 4.0, 20.0, 8.0);
            line(c, p[0], p[1] - 4.0, p[0], p[1] - 10.0);
        }
        tt(c, &format!("CV {}", to_fixed(cv.dist / 1852.0, 1)), w - 76.0, h / 2.0 + 74.0, "center", 14.0);
        if j.pa
            && let Some([gs, loc]) = cv.icls
        {
            let (cx, cy) = (w / 2.0, h / 2.0 + 10.0);
            c.set_line_dash(&[3.0, 4.0]);
            line(c, cx - 70.0, cy + clamp(gs, -1.5, 1.5) * 50.0, cx + 70.0, cy + clamp(gs, -1.5, 1.5) * 50.0);
            line(c, cx - clamp(loc, -3.0, 3.0) * 25.0, cy - 70.0, cx - clamp(loc, -3.0, 3.0) * 25.0, cy + 70.0);
            c.set_line_dash(&[]);
        }
    }
    // weapons
    let count = |v: &[bool]| v.iter().filter(|x| **x).count();
    if s.mode == "AA" {
        if let Some(sk) = &s.seeker
            && let Some(p) = proj_world_dir(f, sk.dir)
        {
            c.begin_path();
            c.arc(p[0], p[1], if sk.locked { 14.0 } else { 40.0 }, 0.0, 6.283);
            c.stroke();
        }
        tt(c, &format!("AIM-9 {}", count(&j.aam)), 70.0, h - 22.0, "center", 15.0);
    } else if s.mode == "AG" {
        tt(c, &format!("MK-82 {}", count(&j.bomb)), 70.0, h - 22.0, "center", 15.0);
        if let Some(cc) = s.ccip
            && let Some(p) = proj_world_pt(f, cc).0
        {
            let px = clamp(p[0], 14.0, w - 14.0);
            let py = clamp(p[1], 14.0, h - 14.0);
            let off = px != p[0] || py != p[1];
            if off {
                c.set_line_dash(&[6.0, 6.0]);
            }
            line(c, fx, fy + 8.0, px, py);
            c.set_line_dash(&[]);
            c.begin_path();
            c.arc(px, py, 7.0, 0.0, 6.283);
            c.stroke();
            c.fill_rect(px - 1.5, py - 1.5, 3.0, 3.0);
            if !off {
                tt(c, "REL", px + 26.0, py + 6.0, "left", 13.0);
            }
        }
    } else {
        tt(c, "NAV", 70.0, h - 22.0, "center", 15.0);
    }
    tt(
        c,
        &format!("{}  GUN {}", if s.arm { "ARM" } else { "SAFE" }, num(j.gun * 5.0)),
        w - 80.0,
        h - 22.0,
        "center",
        14.0,
    );
    if let Some(pp) = s.pipper
        && let Some(p) = on_glass(proj_world_pt(f, pp).0)
    {
        c.begin_path();
        c.arc(p[0], p[1], 18.0, 0.0, 6.283);
        c.stroke();
        c.fill_rect(p[0] - 2.0, p[1] - 2.0, 4.0, 4.0);
        if let Some(tg) = &s.tgt {
            let fr = clamp(tg.range / 1200.0, 0.0, 1.0);
            c.set_line_width(4.0);
            c.begin_path();
            c.arc(p[0], p[1], 22.0, -PI / 2.0, -PI / 2.0 + fr * 6.283);
            c.stroke();
            c.set_line_width(2.2);
        }
    }
    if let Some(tg) = &s.tgt {
        let (p, v) = proj_world_pt(f, tg.pos);
        if let Some(p) = on_glass(p) {
            c.stroke_rect(p[0] - 13.0, p[1] - 13.0, 26.0, 26.0);
            if tg.lock {
                c.begin_path();
                c.move_to(p[0], p[1] - 19.0);
                c.line_to(p[0] + 19.0, p[1]);
                c.line_to(p[0], p[1] + 19.0);
                c.line_to(p[0] - 19.0, p[1]);
                c.close_path();
                c.stroke();
            }
        } else {
            let a = m::atan2(-v.y, v.x);
            line(c, w / 2.0, h / 2.0, w / 2.0 + m::cos(a) * 60.0, h / 2.0 + m::sin(a) * 60.0);
        }
        tt(c, &to_fixed(tg.range / 1852.0, 1), w - 76.0, h / 2.0 + 52.0, "center", 15.0);
        if tg.shoot == Some(true) && f.now % 600.0 < 400.0 {
            tt(c, "SHOOT", w / 2.0, h - 52.0, "center", 22.0);
        }
    }
    // bank angle scale
    {
        let (bx0, by0, br) = (w / 2.0, h - 160.0, 82.0);
        let roll = j.attitude().1;
        for a in [-45.0, -30.0, -20.0, -15.0, -10.0, -5.0, 0.0, 5.0, 10.0, 15.0, 20.0, 30.0, 45.0] {
            let p = a * PI / 180.0;
            let l = if a % 15.0 != 0.0 { 7.0 } else { 13.0 };
            line(c, bx0 + m::sin(p) * br, by0 + m::cos(p) * br, bx0 + m::sin(p) * (br + l), by0 + m::cos(p) * (br + l));
        }
        if roll.abs() < 1.2 {
            let p = roll;
            let x = bx0 + m::sin(p) * (br - 4.0);
            let y = by0 + m::cos(p) * (br - 4.0);
            c.begin_path();
            c.move_to(x, y);
            c.line_to(x - m::cos(p) * 7.0 - m::sin(p) * 12.0, y + m::sin(p) * 7.0 - m::cos(p) * 12.0);
            c.line_to(x + m::cos(p) * 7.0 - m::sin(p) * 12.0, y - m::sin(p) * 7.0 - m::cos(p) * 12.0);
            c.close_path();
            c.stroke();
        }
    }
    // ground warnings
    match s.warn.as_deref() {
        Some("TERRAIN") => {
            if f.now % 600.0 < 300.0 {
                c.set_line_width(5.0);
                c.stroke_rect(w - 76.0 - 52.0, h / 2.0 - 30.0 - 21.0, 104.0, 42.0);
                c.set_line_width(3.0);
            }
        }
        Some(wn) if !wn.is_empty() && f.now % 500.0 < 330.0 => {
            c.set_line_width(4.0);
            line(c, w / 2.0 - 70.0, h / 2.0 - 58.0, w / 2.0 + 70.0, h / 2.0 + 58.0);
            line(c, w / 2.0 + 70.0, h / 2.0 - 58.0, w / 2.0 - 70.0, h / 2.0 + 58.0);
            c.set_line_width(3.0);
        }
        _ => {}
    }
    if j.fuel * LB < s.bingo {
        tt(c, "BINGO", w / 2.0, 122.0, "center", 18.0);
    }
    if j.limiter {
        tt(c, "AOA", w / 2.0 - 110.0, h / 2.0 - 62.0, "center", 15.0);
    }
    if let Some(cat) = &j.cat {
        tt(c, if cat == "hold" { "CAT  -  MIL POWER TO LAUNCH" } else { "CAT" }, w / 2.0, h - 112.0, "center", 15.0);
    }
    if j.wire {
        tt(c, &format!("WIRE {}", num(j.trap_wire)), w / 2.0, h - 112.0, "center", 18.0);
    }
    if j.gear > 0.5 && !j.on_ground && j.eas * KT > 250.0 {
        tt(c, "GEAR", w / 2.0, 96.0, "center", 18.0);
    }
    c.restore();
}

/// The line width a DDI's canvas is left with after the redraw `prev` (which started from its own carried width).
pub(crate) fn ddi_end_line_width(prev: &crate::jetupdate::JetDrawn, name: &str) -> f64 {
    let mut c = Ctx2d::new(360, 360);
    c.set_line_width(prev.carry_lw);
    draw_ddi(&mut c, 360.0, name.ends_with("ddiL"), &prev.f, &prev.dice);
    c.line_width()
}

// ------------------------------------------------------------------------------------------------ the contract

impl JetCockpit {
    /// Every canvas texture the cockpit's materials name, in creation order (`jetcockpit.*`).
    pub fn canvas_names(&self) -> Vec<String> {
        self.canvases.iter().map(|c| c.name.clone()).collect()
    }

    /// The named canvas as the JS would have it now (static ones always the same; a redrawn one as its last redraw
    /// left it; one not drawn on yet, blank); `None` for a name the cockpit does not have. The HI is drawn without its
    /// moving map ([`JetCockpit::draw_canvas_with_map`] takes one).
    pub fn draw_canvas(&self, name: &str, measure: &Measure) -> Option<Tape> {
        self.draw_canvas_with_map(name, measure, None)
    }

    /// [`JetCockpit::draw_canvas`] with the HI's moving map: `world(c, scale)` is main.js's `S.drawMap`, called in the
    /// world's frame (metres, x east, z south, already rotated and scaled about the aircraft).
    pub fn draw_canvas_with_map(&self, name: &str, measure: &Measure, world: Option<WorldMap>) -> Option<Tape> {
        let cv = self.canvases.iter().find(|c| c.name == name)?;
        let (w, h) = (cv.width as f64, cv.height as f64);
        let mut c = Ctx2d::with_measure(cv.width, cv.height, measure.clone());
        let short = name.strip_prefix("jetcockpit.").unwrap_or(name);
        let drawn = self.panel.drawn.get(name);
        if let Some(rest) = short.strip_prefix("lamp.") {
            let (key, state) = rest.rsplit_once('.')?;
            let (_, text, on, off) = CAP.iter().find(|l| l.0 == key)?;
            draw_cap_lamp(&mut c, w, h, text, on, off, state == "on");
            return Some(c.into_tape());
        }
        match short {
            "panelArt" => draw_panel_art(&mut c),
            "consoleL" => draw_console(&mut c, true),
            "consoleR" => draw_console(&mut c, false),
            _ => {
                let Some(d) = drawn else {
                    return matches!(
                        short,
                        "hud"
                            | "disp.ddiL"
                            | "disp.ddiR"
                            | "disp.hi"
                            | "disp.ufc"
                            | "disp.efd"
                            | "disp.stby"
                            | "disp.caut"
                            | "disp.gearLights"
                            | "disp.rwr"
                            | "disp.threat"
                            | "disp.adv"
                    )
                    .then(|| c.into_tape());
                };
                let f = &d.f;
                match short {
                    "hud" => draw_hud(&mut c, f, &d.dice),
                    "disp.ddiL" | "disp.ddiR" => {
                        // the line width the JS canvas carries in (see `JetDrawn::carry_lw`): one call ahead of the
                        // redraw's own, when it is not the default
                        if d.carry_lw != 1.0 {
                            c.set_line_width(d.carry_lw);
                        }
                        draw_ddi(&mut c, w, short == "disp.ddiL", f, &d.dice);
                    }
                    "disp.hi" => draw_map(&mut c, f, world),
                    "disp.ufc" => draw_ufc(&mut c, &f.s),
                    "disp.efd" => draw_efd(&mut c, f),
                    "disp.stby" => draw_stby(&mut c, f),
                    "disp.caut" => draw_caut(&mut c, &f.s),
                    "disp.gearLights" => draw_gear_lights(&mut c, f),
                    "disp.rwr" => {
                        let r = f.s.rwr.as_ref()?;
                        let fw = f.j.forward();
                        draw_rwr(&mut c, 200.0, &r.threats, m::atan2(fw.x, -fw.z), f.t, "alr", f.s.power);
                    }
                    "disp.threat" => draw_threat(&mut c, f),
                    "disp.adv" => draw_adv(&mut c, f),
                    _ => return None,
                }
            }
        }
        Some(c.into_tape())
    }
}
