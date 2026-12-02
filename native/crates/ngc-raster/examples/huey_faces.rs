//! Writes every canvas face of the UH-1H cockpit as a PNG, after the build and after some updates (so that the
//! gauges have been drawn), to look at them outside the program.
//!   cargo run -p ngc-raster --example huey_faces -- <out dir>

use ngc_models_air::hueycockpit::{PanelState, build_huey_cockpit};
use ngc_raster::{Fonts, measure_fn, png_bytes, rasterise};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let out: PathBuf = std::env::args().nth(1).expect("usage: huey_faces <out dir>").into();
    std::fs::create_dir_all(&out).unwrap();
    let fonts = Arc::new(Fonts::system());
    let measure = measure_fn(fonts.clone());
    let mut ck = build_huey_cockpit();
    // a flight state to show on the dials
    let s = PanelState {
        ias: 85.0,
        alt: 1200.0,
        vsi: 300.0,
        pitch: 0.05,
        roll: 0.1,
        hdg: 1.2,
        agl: 150.0,
        nr: 1.0,
        n2: 1.0,
        n1: 0.93,
        torque: 32.0,
        egt: 540.0,
        throttle: 1.0,
        ..PanelState::default()
    };
    ck.clock = [10.0, 8.0, 30.0];
    for i in 0..12 {
        ck.update(1.0 / 60.0, &s, i as f64 * 16.7);
    }
    let mut total = 0.0;
    for cv in ck.canvases.clone() {
        let Some(tape) = ck.draw_canvas(&cv.name, &measure) else { continue };
        let t = Instant::now();
        let r = rasterise(&tape, &fonts);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        total += ms;
        let opaque = r.pixels.data.chunks(4).filter(|p| p[3] == 255).count() as f64 / (cv.width * cv.height) as f64;
        println!(
            "{:36} {:4} x {:4}  {:5} calls  {:7.2} ms  {:5.1} % opaque  {:?}",
            cv.name,
            cv.width,
            cv.height,
            tape.ops.len(),
            ms,
            opaque * 100.0,
            r.notes
        );
        std::fs::write(out.join(format!("{}.png", cv.name.replace(':', "_"))), png_bytes(&r.pixels)).unwrap();
    }
    println!("{} canvases, {total:.0} ms to rasterise them all", ck.canvases.len());
}
