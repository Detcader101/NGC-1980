//! The UH-1H's outside drawings against tools/golden/models/canvas-huey.mjs: the classic model's two decals
//! (hueymodel.js) and the eight stencil canvases of the hi-fi skin's lettering (hueygeo.js glyphs(), as
//! hueyhifi.js's bake calls it), call for call.

use ngc_canvas::{Measure, stub_measure};
use ngc_golden::{Acc, Golden, Tol};
use ngc_models_air::hueymodel::{CLASSIC_TEXTURES, build_huey_classic};
use ngc_models_air::hueytex::GLYPH_TEXT;
use std::sync::Arc;

#[test]
fn huey_outside_canvases_against_the_js() {
    let g = Golden::load("models/canvas-huey.json");
    let stub: Measure = Arc::new(stub_measure);
    let mut acc = Acc::new("huey: classic decals and stencil glyphs", Tol::DEFAULT);
    let classic = build_huey_classic();
    assert_eq!(classic.canvas_names(), CLASSIC_TEXTURES.to_vec());
    for name in CLASSIC_TEXTURES {
        let got = classic.draw_canvas(name, &stub).expect("a classic decal");
        acc.json(&got.to_json(), &g.case(&format!("classic {name}"))["output"], name);
    }
    assert!(classic.draw_canvas("huey.nothing", &stub).is_none());
    for t in GLYPH_TEXT.iter() {
        acc.json(&t.tape(&stub).to_json(), &g.case(&format!("glyph {}", t.key))["output"], t.key);
    }
    assert!(acc.report());
}
