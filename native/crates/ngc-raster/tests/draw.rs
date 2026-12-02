//! Each canvas call lands where the canvas rules say. Pixel values are checked away from edges (antialiasing is the
//! rasteriser's own); areas are checked as coverage sums.

use ngc_canvas::{Ctx2d, Pixels};
use ngc_raster::{Fonts, rasterise};
use std::f64::consts::PI;
use std::sync::Arc;

fn px(p: &Pixels, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * p.width + x) * 4) as usize;
    [p.data[i], p.data[i + 1], p.data[i + 2], p.data[i + 3]]
}
/// The sum of alpha over the canvas, in pixels' worth of full coverage.
fn coverage(p: &Pixels) -> f64 {
    p.data.chunks(4).map(|c| c[3] as f64 / 255.0).sum()
}
fn draw(w: u32, h: u32, f: impl FnOnce(&mut Ctx2d)) -> Pixels {
    let mut c = Ctx2d::new(w, h);
    f(&mut c);
    let r = rasterise(&c.into_tape(), &Fonts::default());
    assert!(r.notes.is_empty(), "notes: {:?}", r.notes);
    r.pixels
}
const CLEAR: [u8; 4] = [0, 0, 0, 0];

#[test]
fn a_new_canvas_is_transparent() {
    let p = draw(8, 4, |_| {});
    assert_eq!((p.width, p.height, p.data.len()), (8, 4, 8 * 4 * 4));
    assert!(p.data.iter().all(|&b| b == 0));
}

#[test]
fn fill_rect_colours_and_transforms() {
    let p = draw(40, 40, |c| {
        c.set_fill_style("#ff8000");
        c.fill_rect(4.0, 6.0, 10.0, 8.0);
        c.save();
        c.translate(20.0, 20.0);
        c.scale(2.0, 0.5);
        c.set_fill_style("rgba(0,0,255,0.5)");
        c.fill_rect(0.0, 0.0, 5.0, 20.0); // 20..30 x 20..30 on the canvas
        c.restore();
        c.fill_rect(30.0, 0.0, 2.0, 2.0); // the orange is back after restore
    });
    assert_eq!(px(&p, 5, 7), [255, 128, 0, 255]);
    assert_eq!(px(&p, 13, 13), [255, 128, 0, 255]);
    assert_eq!(px(&p, 14, 7), CLEAR);
    assert_eq!(px(&p, 3, 7), CLEAR);
    let b = px(&p, 25, 25);
    assert!(b[0] == 0 && b[1] == 0 && b[2] == 255 && (b[3] as i32 - 128).abs() <= 1, "half-transparent blue: {b:?}");
    assert_eq!(px(&p, 31, 25), CLEAR);
    assert_eq!(px(&p, 30, 1), [255, 128, 0, 255]);
}

#[test]
fn rotation_turns_clockwise_on_a_y_down_canvas() {
    // a bar along +x from the centre, turned a quarter: it must point down the canvas
    let p = draw(40, 40, |c| {
        c.translate(20.0, 20.0);
        c.rotate(PI / 2.0);
        c.set_fill_style("#fff");
        c.fill_rect(2.0, -2.0, 14.0, 4.0);
    });
    assert_eq!(px(&p, 20, 30)[3], 255);
    assert_eq!(px(&p, 30, 20), CLEAR);
    assert_eq!(px(&p, 20, 10), CLEAR);
}

#[test]
fn arcs_fill_and_sweep() {
    // a full disc: area pi r^2
    let p = draw(64, 64, |c| {
        c.begin_path();
        c.arc(32.0, 32.0, 20.0, 0.0, PI * 2.0);
        c.fill();
    });
    let want = PI * 400.0;
    assert!((coverage(&p) - want).abs() < want * 0.01, "disc area {} want {want}", coverage(&p));
    assert_eq!(px(&p, 32, 32), [0, 0, 0, 255]);
    // a quarter from 0 to 90 degrees is the lower right quadrant (clockwise on the canvas); with the flag, the other three
    let quarter = |ccw: bool| {
        draw(64, 64, |c| {
            c.begin_path();
            c.move_to(32.0, 32.0);
            c.arc_ccw(32.0, 32.0, 20.0, 0.0, PI / 2.0, ccw);
            c.close_path();
            c.fill();
        })
    };
    let (cw, ccw) = (quarter(false), quarter(true));
    assert_eq!(px(&cw, 40, 40)[3], 255);
    assert_eq!(px(&cw, 24, 24), CLEAR);
    assert!((coverage(&cw) - want / 4.0).abs() < want * 0.01);
    assert_eq!(px(&ccw, 40, 40), CLEAR);
    assert_eq!(px(&ccw, 24, 24)[3], 255);
    assert!((coverage(&ccw) - want * 0.75).abs() < want * 0.01);
}

#[test]
fn strokes_width_caps_dashes_and_scale() {
    // a horizontal line 4 wide: 2 above and below
    let p = draw(40, 20, |c| {
        c.set_stroke_style("#00ff00");
        c.set_line_width(4.0);
        c.begin_path();
        c.move_to(5.0, 10.0);
        c.line_to(35.0, 10.0);
        c.stroke();
    });
    assert_eq!(px(&p, 20, 8), [0, 255, 0, 255]);
    assert_eq!(px(&p, 20, 11), [0, 255, 0, 255]);
    assert_eq!(px(&p, 20, 7), CLEAR);
    assert_eq!(px(&p, 20, 12), CLEAR);
    assert_eq!(px(&p, 3, 10), CLEAR); // butt cap
    assert!((coverage(&p) - 120.0).abs() < 1.0);
    // round caps add a disc; a scaled canvas scales the pen
    let round = draw(40, 20, |c| {
        c.set_line_width(4.0);
        c.set_line_cap("round");
        c.begin_path();
        c.move_to(5.0, 10.0);
        c.line_to(35.0, 10.0);
        c.stroke();
    });
    assert!((coverage(&round) - (120.0 + PI * 4.0)).abs() < 1.5, "{}", coverage(&round));
    let scaled = draw(40, 40, |c| {
        c.scale(2.0, 2.0);
        c.set_line_width(4.0);
        c.begin_path();
        c.move_to(2.0, 10.0);
        c.line_to(18.0, 10.0);
        c.stroke();
    });
    assert!((coverage(&scaled) - 32.0 * 8.0).abs() < 2.0, "{}", coverage(&scaled));
    // dashes: 6 on, 4 off over 30 px = 3 dashes of 6
    let dashed = draw(40, 20, |c| {
        c.set_line_width(2.0);
        c.set_line_dash(&[6.0, 4.0]);
        c.begin_path();
        c.move_to(5.0, 10.0);
        c.line_to(35.0, 10.0);
        c.stroke();
    });
    assert!((coverage(&dashed) - 36.0).abs() < 1.0, "{}", coverage(&dashed));
    assert_eq!(px(&dashed, 7, 10)[3], 255);
    assert_eq!(px(&dashed, 13, 10), CLEAR);
    // strokeRect: a frame, hollow inside
    let frame = draw(40, 40, |c| {
        c.set_line_width(2.0);
        c.stroke_rect(10.0, 10.0, 20.0, 20.0);
    });
    assert_eq!(px(&frame, 20, 10)[3], 255);
    assert_eq!(px(&frame, 20, 20), CLEAR);
}

#[test]
fn clear_rect_clip_and_restore() {
    let p = draw(40, 40, |c| {
        c.set_fill_style("#fff");
        c.fill_rect(0.0, 0.0, 40.0, 40.0);
        c.clear_rect(10.0, 10.0, 10.0, 10.0);
        c.save();
        c.begin_path();
        c.rect(24.0, 24.0, 8.0, 8.0);
        c.clip();
        c.set_fill_style("#f00");
        c.fill_rect(0.0, 0.0, 40.0, 40.0); // only inside the clip
        c.restore();
        c.set_fill_style("#00f");
        c.fill_rect(36.0, 36.0, 4.0, 4.0); // the clip is gone
    });
    assert_eq!(px(&p, 15, 15), CLEAR);
    assert_eq!(px(&p, 5, 5), [255, 255, 255, 255]);
    assert_eq!(px(&p, 28, 28), [255, 0, 0, 255]);
    assert_eq!(px(&p, 22, 28), [255, 255, 255, 255]);
    assert_eq!(px(&p, 38, 38), [0, 0, 255, 255]);
}

#[test]
fn global_alpha_and_composite_operations() {
    let p = draw(40, 20, |c| {
        c.set_fill_style("#fff");
        c.fill_rect(0.0, 0.0, 40.0, 20.0);
        c.set_global_alpha(0.5);
        c.set_fill_style("#000");
        c.fill_rect(0.0, 0.0, 10.0, 20.0); // half black over white
        c.set_global_alpha(1.0);
        c.set_global_composite_operation("destination-out");
        c.fill_rect(20.0, 0.0, 10.0, 20.0); // punches a hole
    });
    let g = px(&p, 5, 10);
    assert!((g[0] as i32 - 128).abs() <= 1 && g[3] == 255, "{g:?}");
    assert_eq!(px(&p, 25, 10), CLEAR);
    assert_eq!(px(&p, 35, 10), [255, 255, 255, 255]);
    // destination-in keeps the canvas only where the shape is: everything outside it goes
    let p = draw(40, 20, |c| {
        c.set_fill_style("#0f0");
        c.fill_rect(0.0, 0.0, 40.0, 20.0);
        c.set_global_composite_operation("destination-in");
        c.fill_rect(10.0, 5.0, 10.0, 10.0);
    });
    assert_eq!(px(&p, 15, 10), [0, 255, 0, 255]);
    assert_eq!(px(&p, 5, 10), CLEAR);
    assert_eq!(px(&p, 30, 2), CLEAR);
}

#[test]
fn gradients() {
    let p = draw(100, 20, |c| {
        let g = c.create_linear_gradient(0.0, 0.0, 100.0, 0.0);
        c.add_color_stop(g, 0.0, "#000");
        c.add_color_stop(g, 1.0, "#fff");
        c.set_fill_gradient(g);
        c.fill_rect(0.0, 0.0, 100.0, 20.0);
    });
    for (x, want) in [(1u32, 4i32), (50, 129), (98, 251)] {
        let v = px(&p, x, 10);
        assert!((v[0] as i32 - want).abs() <= 3 && v[3] == 255, "x {x}: {v:?}");
    }
    // radial, the game's usual form: one centre, from the middle outwards, fading out
    let p = draw(64, 64, |c| {
        let g = c.create_radial_gradient(32.0, 32.0, 0.0, 32.0, 32.0, 32.0);
        c.add_color_stop(g, 0.0, "rgba(255,255,255,1)");
        c.add_color_stop(g, 1.0, "rgba(255,255,255,0)");
        c.set_fill_gradient(g);
        c.fill_rect(0.0, 0.0, 64.0, 64.0);
    });
    assert!(px(&p, 32, 32)[3] > 245);
    let mid = px(&p, 48, 32)[3] as i32;
    assert!((mid - 128).abs() <= 6, "half way out: {mid}");
    assert!(px(&p, 63, 32)[3] < 10);
    assert_eq!(px(&p, 1, 1)[3], 0);
    // a start circle: the first colour holds inside it
    let p = draw(64, 64, |c| {
        let g = c.create_radial_gradient(32.0, 32.0, 16.0, 32.0, 32.0, 32.0);
        c.add_color_stop(g, 0.0, "#f00");
        c.add_color_stop(g, 1.0, "#00f");
        c.set_fill_gradient(g);
        c.fill_rect(0.0, 0.0, 64.0, 64.0);
    });
    assert_eq!(px(&p, 32, 32), [255, 0, 0, 255]);
    assert_eq!(px(&p, 40, 32), [255, 0, 0, 255]);
    // the pixel's centre is 24.5 from the middle: (24.5 - 16) / 16 = 0.53 of the way from red to blue
    let m = px(&p, 56, 32);
    assert!((m[0] as i32 - 120).abs() <= 3 && (m[2] as i32 - 135).abs() <= 3 && m[1] == 0, "{m:?}");
}

#[test]
fn draw_image_and_put_image_data() {
    let mut src = Ctx2d::new(8, 8);
    src.set_fill_style("#f00");
    src.fill_rect(0.0, 0.0, 4.0, 8.0);
    src.set_fill_style("#00f");
    src.fill_rect(4.0, 0.0, 4.0, 8.0);
    let src = Arc::new(src.into_tape());
    let p = draw(48, 24, |c| {
        c.draw_image(&src, 2.0, 2.0); // as it is
        c.draw_image_scaled(&src, 16.0, 0.0, 16.0, 16.0); // twice the size
        c.draw_image_sub(&src, 4.0, 0.0, 4.0, 8.0, 36.0, 4.0, 8.0, 8.0); // the blue half only
        let d = Pixels::from_rgba(2, 1, vec![10, 20, 30, 255, 200, 100, 50, 128]);
        c.put_image_data(&d, 0.0, 20.0);
    });
    assert_eq!(px(&p, 3, 5), [255, 0, 0, 255]);
    assert_eq!(px(&p, 8, 5), [0, 0, 255, 255]);
    assert_eq!(px(&p, 11, 5), CLEAR);
    assert_eq!(px(&p, 18, 8), [255, 0, 0, 255]);
    assert_eq!(px(&p, 30, 8), [0, 0, 255, 255]);
    assert_eq!(px(&p, 38, 8), [0, 0, 255, 255]);
    assert_eq!(px(&p, 42, 8), [0, 0, 255, 255]);
    assert_eq!(px(&p, 0, 20), [10, 20, 30, 255]);
    let h = px(&p, 1, 20);
    // through the premultiplied bitmap and back: within one level
    assert!(
        (h[0] as i32 - 200).abs() <= 1
            && (h[1] as i32 - 100).abs() <= 1
            && (h[2] as i32 - 50).abs() <= 1
            && h[3] == 128,
        "{h:?}"
    );
}

#[test]
fn what_a_browser_ignores_is_ignored() {
    let p = draw(20, 20, |c| {
        c.set_fill_style("#0f0");
        c.set_fill_style("no such colour"); // kept: green
        c.set_line_width(-3.0); // kept: 1
        c.set_global_alpha(7.0); // kept: 1
        c.fill_rect(0.0, 0.0, 10.0, 10.0);
        c.fill_rect(f64::NAN, 0.0, 10.0, 10.0); // nothing
        c.line_to(f64::INFINITY, 3.0); // nothing
        c.restore(); // nothing saved
    });
    assert_eq!(px(&p, 5, 5), [0, 255, 0, 255]);
    assert_eq!(px(&p, 15, 15), CLEAR);
}

#[test]
fn unsupported_things_are_named() {
    let mut c = Ctx2d::new(8, 8);
    c.set_shadow_blur(4.0);
    c.set_filter("blur(2px)");
    c.fill_rect(0.0, 0.0, 4.0, 4.0);
    let r = rasterise(&c.into_tape(), &Fonts::default());
    assert_eq!(r.notes.len(), 2, "{:?}", r.notes);
}

/// Text needs the machine's fonts: without any, this test says so and passes.
#[test]
fn text_lands_where_the_alignment_says() {
    let fonts = Fonts::system();
    if fonts.is_empty() {
        println!("no fonts found on this machine: the text test did not run");
        return;
    }
    println!("fonts: {:?}", fonts.families());
    println!(
        "'bold 20px Arial, \"Liberation Sans\", Helvetica, sans-serif' -> {:?}",
        fonts.resolve("bold 20px Arial, \"Liberation Sans\", Helvetica, sans-serif")
    );
    println!("'12px monospace' -> {:?}", fonts.resolve("12px monospace"));
    let font = "bold 24px Arial, \"Liberation Sans\", Helvetica, sans-serif";
    let w = fonts.measure(font, "ALT 1980");
    assert!(w > 60.0 && w < 160.0, "measured {w}");
    assert!((fonts.measure(font, "ALT 1980ALT 1980") - 2.0 * w).abs() < 4.0);
    let ink = |align: &str, baseline: &str| -> (f64, f64, f64, f64) {
        let mut c = Ctx2d::new(200, 80);
        c.set_fill_style("#fff");
        c.set_font(font);
        c.set_text_align(align);
        c.set_text_baseline(baseline);
        c.fill_text("ALT 1980", 100.0, 40.0);
        let r = rasterise(&c.into_tape(), &fonts);
        assert!(r.notes.is_empty(), "{:?}", r.notes);
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for y in 0..80 {
            for x in 0..200 {
                if px(&r.pixels, x, y)[3] > 128 {
                    (x0, x1, y0, y1) = (x0.min(x as f64), x1.max(x as f64), y0.min(y as f64), y1.max(y as f64));
                }
            }
        }
        (x0, x1, y0, y1)
    };
    let (x0, x1, y0, y1) = ink("center", "middle");
    println!("centre / middle: ink x {x0}..{x1}, y {y0}..{y1}; measured width {w:.1}");
    assert!(((x0 + x1) / 2.0 - 100.0).abs() < 3.0, "centred on x 100");
    assert!((x1 - x0 - w).abs() < 6.0, "as wide as it measures");
    assert!(((y0 + y1) / 2.0 - 40.0).abs() < 4.0, "capitals and digits sit about the middle line");
    let (l0, _, _, lb) = ink("left", "alphabetic");
    assert!((l0 - 100.0).abs() < 4.0, "left-aligned text starts at x");
    assert!((lb - 40.0).abs() < 2.0, "capitals stand on the baseline: {lb}");
    let (_, r1, t0, _) = ink("right", "top");
    assert!((r1 - 100.0).abs() < 4.0, "right-aligned text ends at x");
    assert!(t0 > 40.0 && t0 < 50.0, "under the top line: {t0}");
}
