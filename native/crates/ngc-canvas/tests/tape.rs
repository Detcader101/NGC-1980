//! The Rust recorder against the Node recorder (tools/golden/canvas/tape.mjs): the same script of calls, every form
//! the game's 2D drawings use, must leave the same tape.

use ngc_canvas::{Ctx2d, Pixels, Style};
use ngc_golden::{Acc, Golden, Tol};
use std::f64::consts::PI;
use std::sync::Arc;

#[test]
fn script() {
    let g = Golden::load("canvas/tape.json");
    let mut bg = Ctx2d::new(32, 16);
    bg.set_fill_style("#123");
    bg.fill_rect(0.0, 0.0, 32.0, 16.0);
    let bg = Arc::new(bg.into_tape());

    let mut c = Ctx2d::new(64, 48);
    c.save();
    c.translate(3.0, 4.5);
    c.rotate(0.25);
    c.scale(2.0, -1.0);
    c.set_transform(1.0, 0.0, 0.0, 1.0, 0.5, 0.5);
    c.set_fill_style("rgba(255,0,0,0.5)");
    c.set_stroke_style("#0f0");
    c.set_line_width(2.5);
    c.set_line_cap("round");
    c.set_line_join("bevel");
    c.set_miter_limit(4.0);
    c.set_line_dash(&[4.0, 2.0]);
    c.set_line_dash_offset(1.0);
    c.set_font("bold 12px Arial");
    c.set_text_align("center");
    c.set_text_baseline("middle");
    c.set_global_alpha(0.75);
    c.set_global_composite_operation("destination-out");
    c.set_shadow_blur(4.0);
    c.set_shadow_color("#000");
    c.set_image_smoothing_enabled(false);
    c.set_filter("blur(2px)");
    c.begin_path();
    c.move_to(1.0, 2.0);
    c.line_to(3.0, 4.0);
    c.arc(10.0, 10.0, 5.0, 0.0, PI);
    c.arc_ccw(10.0, 10.0, 5.0, 0.0, 1.0, true);
    c.ellipse(20.0, 20.0, 6.0, 3.0, 0.5, 0.0, 6.0);
    c.ellipse_ccw(20.0, 20.0, 6.0, 3.0, 0.5, 6.0, 0.0, true);
    c.rect(1.0, 1.0, 5.0, 5.0);
    c.round_rect(2.0, 2.0, 8.0, 8.0, 2.0);
    c.quadratic_curve_to(1.0, 2.0, 3.0, 4.0);
    c.bezier_curve_to(1.0, 2.0, 3.0, 4.0, 5.0, 6.0);
    c.close_path();
    c.fill();
    c.stroke();
    c.clip();
    c.fill_rect(0.0, 0.0, 10.0, 10.0);
    c.stroke_rect(1.0, 1.0, 8.0, 8.0);
    c.clear_rect(2.0, 2.0, 4.0, 4.0);
    c.fill_text("ALT", 5.0, 6.0);
    c.fill_text_max("x", 1.0, 2.0, 30.0);
    c.stroke_text("N", 1.0, 2.0);
    let lg = c.create_linear_gradient(0.0, 0.0, 64.0, 0.0);
    c.add_color_stop(lg, 0.0, "#000");
    c.add_color_stop(lg, 1.0, "#fff");
    c.set_fill_gradient(lg);
    let rg = c.create_radial_gradient(32.0, 24.0, 2.0, 32.0, 24.0, 20.0);
    c.add_color_stop(rg, 0.5, "red");
    c.set_stroke_gradient(rg);
    c.draw_image(&bg, 0.0, 0.0);
    c.draw_image_scaled(&bg, 1.0, 2.0, 16.0, 8.0);
    c.draw_image_sub(&bg, 0.0, 0.0, 8.0, 8.0, 4.0, 4.0, 16.0, 16.0);
    let d = Pixels::from_rgba(2, 2, vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 8, 7, 6]);
    c.put_image_data(&d, 3.0, 3.0);
    // state read back
    let w0 = c.line_width();
    c.save();
    c.set_line_width(9.0);
    c.set_font("8px monospace");
    let wide = c.measure_text("h\u{e9}llo \u{1f680}"); // 8 UTF-16 units: the rocket is a surrogate pair
    c.restore();
    c.set_line_width(c.line_width() + w0 + wide);
    let font = format!("{}, sans-serif", c.font());
    c.set_font(&font);
    let mut dash = c.line_dash().to_vec();
    dash.push(c.line_dash_offset());
    c.set_line_dash(&dash);
    c.line_to(f64::NAN, f64::INFINITY);
    c.line_to(f64::NEG_INFINITY, 0.0);
    c.restore();
    c.restore();
    c.set_global_alpha(c.global_alpha() / 2.0);
    // the first restore brought back the state of the opening save(): a new context's black, not the gradient
    assert_eq!(c.fill_style(), &Style::Color("#000000".into()));
    assert_eq!((c.width(), c.height()), (64, 48));

    let mut acc = Acc::new("canvas tape: the script", Tol::EXACT);
    acc.json(&c.tape().to_json(), &g.case("script")["output"], "script");
    assert!(acc.report());
    assert!(acc.n > 250, "the comparison walked the whole tape ({} values)", acc.n);
}

#[test]
fn resized() {
    let g = Golden::load("canvas/tape.json");
    let mut c = Ctx2d::new(300, 150);
    c.fill_rect(0.0, 0.0, 5.0, 5.0);
    c.resize(128, 96);
    c.set_fill_style("#fff");
    c.fill_rect(0.0, 0.0, 128.0, 96.0);
    let mut acc = Acc::new("canvas tape: a resized canvas starts again", Tol::EXACT);
    acc.json(&c.into_tape().to_json(), &g.case("resized")["output"], "resized");
    assert!(acc.report());
}

/// The comparison itself must notice a difference: a wrong number, a wrong string, a missing call.
#[test]
fn the_comparison_bites() {
    let g = Golden::load("canvas/tape.json");
    let want = &g.case("resized")["output"];
    for (label, build) in [
        (
            "a number",
            (|c: &mut Ctx2d| {
                c.set_fill_style("#fff");
                c.fill_rect(0.0, 0.0, 128.0, 96.5);
            }) as fn(&mut Ctx2d),
        ),
        ("a string", |c: &mut Ctx2d| {
            c.set_fill_style("#ffe");
            c.fill_rect(0.0, 0.0, 128.0, 96.0);
        }),
        ("a missing call", |c: &mut Ctx2d| c.set_fill_style("#fff")),
        ("another call", |c: &mut Ctx2d| {
            c.set_fill_style("#fff");
            c.stroke_rect(0.0, 0.0, 128.0, 96.0);
        }),
    ] {
        let mut c = Ctx2d::new(128, 96);
        build(&mut c);
        let mut acc = Acc::new(label, Tol::EXACT);
        acc.json(&c.into_tape().to_json(), want, "resized");
        assert!(acc.bad > 0, "{label}: the comparison let it through");
    }
}
