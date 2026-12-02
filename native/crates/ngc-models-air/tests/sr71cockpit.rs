//! buildSR71Cockpit (game/js/units/air/sr71cockpit.js), the build, against tools/golden/models/sr71cockpit.mjs.

mod common;

use common::{Count, Pairing, TexMap, check_geometries, check_paired_materials, check_tree, totals};
use ngc_golden::{Golden, Tol, f64s};
use ngc_models_air::sr71cockpit::{PANEL_DIST, PANEL_DROP, PANEL_TILT, build_sr71_cockpit};

#[test]
fn sr71_cockpit_build_against_the_js() {
    let g = Golden::load("models/sr71cockpit.json");
    let b = &g.case("build")["output"];
    let mut c = build_sr71_cockpit();
    let mut pairing = Pairing::default();
    let mut k = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("build", &mut c.model, ow, true, &[], &mut pairing, &mut k);
    println!("build: {} objects; world matrices {}", ow.len(), k.share());
    let t = check_geometries(&objs, &c.model, ow, b["geometries"].as_array().unwrap());
    println!("{}", t.summary("geometry"));
    let mut tex = TexMap::default();
    let mw = &g.case("materials")["output"];
    let (np, mc) = check_paired_materials(&c.model, &pairing, &mw["materials"], &mut tex);
    println!("materials: {np} paired, {}", mc.share());
    let tw = mw["textures"].as_array().unwrap();
    for ti in tw {
        let id = ti["id"].as_str().unwrap();
        let rs = c
            .canvases
            .iter()
            .find(|cv| tex.js_of(&cv.name).as_deref() == Some(id))
            .unwrap_or_else(|| panic!("canvas {id} not paired"));
        assert_eq!(
            (rs.width as f64, rs.height as f64),
            (ti["w"].as_f64().unwrap(), ti["h"].as_f64().unwrap()),
            "{}",
            rs.name
        );
    }
    // the dial slots: the JS keeps those with a dial function (every gauge here has one)
    let ws = b["slots"].as_array().unwrap();
    let drawn: Vec<_> = c.slots.iter().filter(|s| s.drawn).collect();
    assert_eq!(drawn.len(), ws.len());
    for (s, w) in drawn.iter().zip(ws) {
        assert_eq!(vec![s.x, s.y, s.w], f64s(w), "{}", s.key);
    }
    k.num("dist", PANEL_DIST, b["panelPose"]["dist"].as_f64().unwrap(), Tol::EXACT);
    k.num("drop", PANEL_DROP, b["panelPose"]["drop"].as_f64().unwrap(), Tol::EXACT);
    k.num("tilt", PANEL_TILT, b["panelPose"]["tilt"].as_f64().unwrap(), Tol::EXACT);
    println!("{} canvases, {} slots; totals: {}", tw.len(), c.slots.len(), totals(&c.model, &[]));
}
