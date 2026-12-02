//! Draws a sample instrument face with the gauge kit and writes it as `face.png` plus `face.replay.json` (the same
//! drawing for a browser: tools/canvas-ab.mjs replays it on a real canvas and compares the two pictures).
//!   cargo run -p ngc-raster --example face -- <out dir> [font dir]
//! With a font dir only the fonts in it are used (to match a browser that has only those).

use ngc_canvas::Ctx2d;
use ngc_models_air::gaugekit as k;
use ngc_raster::{Fonts, measure_fn, png_bytes, rasterise};
use std::path::PathBuf;
use std::sync::Arc;

fn main() {
    let mut args = std::env::args().skip(1);
    let out: PathBuf = args.next().expect("usage: face <out dir> [font dir]").into();
    let fonts = Arc::new(match args.next() {
        Some(dir) => Fonts::from_dirs(&[dir.into()]),
        None => Fonts::system(),
    });
    println!("fonts: {:?}", fonts.families());
    for f in [format!("bold 20px {}", k::SANS), format!("14px {}", k::MONO)] {
        println!("  {f} -> {:?}", fonts.resolve(&f));
    }
    let w = 256.0;
    let map = |v: f64| k::lin(0.0, -150.0, 160.0, 150.0, v);
    let mut face = Ctx2d::with_measure(256, 256, measure_fn(fonts.clone()));
    k::dial_face(
        &mut face,
        w,
        &k::DialFace {
            map: &map,
            v0: 0.0,
            v1: 160.0,
            minor: 5.0,
            major: 20.0,
            bands: &[(40.0, 100.0, "#3c8c3c"), (100.0, 130.0, "#d8b020")],
            reds: &[130.0],
            labels: &[(0.0, "0"), (40.0, "40"), (80.0, "80"), (120.0, "120"), (160.0, "160")],
            lr: None,
            ls: None,
            title: Some("AIRSPEED|KNOTS"),
            ty: None,
            ts: None,
        },
    );
    let face = face.snapshot();
    let mut c = Ctx2d::with_measure(256, 256, measure_fn(fonts.clone()));
    c.draw_image(&face, 0.0, 0.0);
    k::drum(&mut c, 98.0, 62.0, 60.0, 20.0, 1980.0, 5, "#f2f2ea", "#050505");
    k::barber(&mut c, 150.0, 150.0, 40.0, 14.0);
    k::off_flag(&mut c, w, "OFF", 0.3, 0.62, -0.35);
    k::txt_full(&mut c, "x100 FT", 128.0, 100.0, "#cfcdc0", 11.0, "center", k::MONO, false);
    k::needle(&mut c, w / 2.0, map(92.0), w * 0.4);
    k::hub(&mut c, w / 2.0, 0.09);
    let tape = c.into_tape();
    let r = rasterise(&tape, &fonts);
    for n in &r.notes {
        println!("note: {n}");
    }
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("face.png"), png_bytes(&r.pixels)).unwrap();
    std::fs::write(out.join("face.replay.json"), tape.to_replay_json().to_string()).unwrap();
    println!("wrote {} and face.replay.json ({} calls)", out.join("face.png").display(), tape.ops.len());
}
