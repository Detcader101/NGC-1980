//! A whole instrument face through both halves: the gauge kit's calls (ngc-models-air, at parity with the JS) drawn
//! by this crate. With `NGC_EVIDENCE_DIR` set the picture is written there as a PNG to look at.

use ngc_canvas::Ctx2d;
use ngc_models_air::gaugekit as k;
use ngc_raster::{Fonts, measure_fn, png_bytes, rasterise};
use std::sync::Arc;

#[test]
fn an_airspeed_face() {
    let fonts = Arc::new(Fonts::system());
    let w = 256.0;
    let map = |v: f64| k::lin(0.0, -150.0, 160.0, 150.0, v);
    // the face once, as the cockpits do it, then the needle and the hub over a copy of it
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
    k::needle(&mut c, w / 2.0, map(92.0), w * 0.4);
    k::hub(&mut c, w / 2.0, 0.09);
    let r = rasterise(&c.into_tape(), &fonts);
    let p = &r.pixels;
    let px = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * p.width + x) * 4) as usize;
        [p.data[i], p.data[i + 1], p.data[i + 2], p.data[i + 3]]
    };
    if let Ok(dir) = std::env::var("NGC_EVIDENCE_DIR") {
        let path = std::path::Path::new(&dir).join("canvas-01-airspeed-face.png");
        std::fs::write(&path, png_bytes(p)).unwrap();
        println!("wrote {}", path.display());
    }
    // the face is a disc: opaque and near black inside, nothing in the corners
    assert_eq!(px(2, 2), [0, 0, 0, 0]);
    assert_eq!(px(128, 220), [12, 13, 14, 255]);
    // the hub's grey at the centre; the green band on its arc (86 % of the radius, between the ticks of 70 and 75 knots)
    assert_eq!(px(128, 128), [0x2a, 0x2b, 0x2c, 255]);
    let [gx, gy] = k::p2(128.0, 128.0 * 0.86, map(72.5));
    assert_eq!(px(gx as u32, gy as u32), [0x3c, 0x8c, 0x3c, 255]);
    // the needle's light tone on its line, at 60 % of its length
    let [nx, ny] = k::p2(128.0, w * 0.4 * 0.6, map(92.0));
    let n = px(nx as u32, ny as u32);
    assert!(n[0] > 220 && n[1] > 220 && n[2] > 200, "the needle at {nx:.0}, {ny:.0}: {n:?}");
    if fonts.is_empty() {
        println!("no fonts found on this machine: the face has no lettering");
        assert!(r.notes.iter().any(|n| n.contains("no font")));
    } else {
        assert!(r.notes.is_empty(), "{:?}", r.notes);
        // the drum's digits are light on its black window
        let lit = (98..158).flat_map(|x| (62..82).map(move |y| (x, y))).filter(|&(x, y)| px(x, y)[0] > 180).count();
        assert!(lit > 60, "digits in the drum window: {lit} light pixels");
    }
}
