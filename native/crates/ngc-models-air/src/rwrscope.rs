//! `game/js/units/defence/cm.js` `drawRwr`: the radar warning scope the cockpits draw (the UH-1H's AN/APR-39, the
//! jets' ALR style), on a [`Ctx2d`], call for call. The threats are the RWR picture of the frame (`RWR.threats`, filled
//! by the war: ngc-war's `defence::cm`); `t` is the clock in seconds (`performance.now() / 1000`), which blinks the
//! missile strobes.

use ngc_canvas::Ctx2d;
use ngc_core::jsmath as m;
use ngc_core::jsutil::js_num_str;
use std::f64::consts::PI;

/// One threat on the scope (`RWR.threats[i]`): kind (`T` TALON, `L` LANCE laser, `A` other gun, `W` a WASP's sensor,
/// `M` a missile, `2` SA-2 FAN SONG, `S` SPOON REST search), bearing (rad, world), lock (0..1), locked, firing.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct RwrThreat {
    pub kind: String,
    pub brg: f64,
    pub lock: f64,
    pub locked: bool,
    pub firing: bool,
}

/// `drawRwr(c, W, rwr, yaw, t, style = 'apr39', power = true)`: `style` `apr39` (strobes) or `alr` (letters).
#[allow(clippy::too_many_arguments)]
pub fn draw_rwr(c: &mut Ctx2d, w: f64, threats: &[RwrThreat], yaw: f64, t: f64, style: &str, power: bool) {
    let r = w / 2.0;
    c.save();
    c.clear_rect(0.0, 0.0, w, w);
    c.set_fill_style("#050806");
    c.begin_path();
    c.arc(r, r, r, 0.0, 6.283);
    c.fill();
    if !power {
        c.restore();
        return;
    }
    let alr = style == "alr";
    let g = if alr { "#8dff8a" } else { "#6cff7a" };
    let dim = if alr { "#2c6a30" } else { "#245a2c" };
    c.set_stroke_style(dim);
    c.set_line_width(m::max(1.0, w / 140.0));
    for k in [0.33, 0.66, 0.94] {
        c.begin_path();
        c.arc(r, r, r * k, 0.0, 6.283);
        c.stroke();
    }
    for a in 0..12 {
        let a = a as f64;
        let (s, co) = (m::sin(a * PI / 6.0), m::cos(a * PI / 6.0));
        c.begin_path();
        c.move_to(r + s * r * 0.86, r - co * r * 0.86);
        c.line_to(r + s * r * 0.94, r - co * r * 0.94);
        c.stroke();
    }
    // aircraft symbol at the centre
    c.set_stroke_style(g);
    c.set_line_width(m::max(1.5, w / 90.0));
    c.begin_path();
    c.move_to(r, r - r * 0.09);
    c.line_to(r, r + r * 0.08);
    c.move_to(r - r * 0.08, r);
    c.line_to(r + r * 0.08, r);
    c.stroke();
    let blink = (t * 4.0) % 1.0 < 0.55;
    let ring_of = |o: &RwrThreat| {
        if o.kind == "M" {
            0.3
        } else if o.locked || o.firing {
            0.45
        } else {
            0.62 + 0.25 * (1.0 - o.lock)
        }
    };
    let mut top: Option<&RwrThreat> = None;
    for o in threats {
        let rel = o.brg - yaw;
        let (s, co) = (m::sin(rel), m::cos(rel));
        // ring by lethality: missiles and locks on the inner ring, tracking mid, search outer
        let ring = ring_of(o);
        // `(o.kind === 'M') > (top.kind === 'M') || o.lock > top.lock`
        if top.is_none_or(|tp| (o.kind == "M" && tp.kind != "M") || o.lock > tp.lock) {
            top = Some(o);
        }
        let (x, y) = (r + s * r * ring, r - co * r * ring);
        if style == "apr39" {
            let len = r * (0.3 + 0.6 * (if o.kind == "M" { 1.0 } else { 0.35 + 0.65 * o.lock }));
            if o.kind == "M" && !blink {
                continue;
            }
            c.set_stroke_style(if o.kind == "M" || o.locked {
                "#c8ffd0"
            } else if o.kind == "S" {
                dim
            } else {
                g
            });
            c.set_line_width(m::max(2.0, w / (if o.locked || o.kind == "M" { 45.0 } else { 70.0 })));
            c.begin_path();
            c.move_to(r + s * r * 0.12, r - co * r * 0.12);
            c.line_to(r + s * len, r - co * len);
            c.stroke();
            if o.kind == "L" {
                // the laser: a dot on the strobe
                c.begin_path();
                c.arc(r + s * len, r - co * len, w / 40.0, 0.0, 6.283);
                c.stroke();
            }
        } else {
            if o.kind == "M" && !blink {
                continue;
            }
            c.set_fill_style(g);
            c.set_font(&format!("bold {}px Consolas, monospace", js_num_str(m::round(w / 8.0))));
            c.set_text_align("center");
            c.set_text_baseline("middle");
            let letter = match o.kind.as_str() {
                k @ ("M" | "L" | "W" | "2" | "S") => k,
                "T" => "8",
                _ => "A",
            };
            c.fill_text(letter, x, y);
            if o.locked || o.firing {
                c.set_stroke_style(g);
                c.set_line_width(m::max(1.5, w / 100.0));
                c.begin_path();
                c.arc(x, y, w / 11.0, 0.0, 6.283);
                c.stroke();
            }
        }
    }
    if let (true, Some(tp)) = (alr, top) {
        // the highest threat gets the diamond
        let rel = tp.brg - yaw;
        let ring = ring_of(tp);
        let (x, y) = (r + m::sin(rel) * r * ring, r - m::cos(rel) * r * ring);
        let d = w / 9.0;
        c.set_stroke_style(g);
        c.set_line_width(m::max(1.5, w / 100.0));
        c.begin_path();
        c.move_to(x, y - d);
        c.line_to(x + d, y);
        c.line_to(x, y + d);
        c.line_to(x - d, y);
        c.close_path();
        c.stroke();
    }
    c.restore();
}
