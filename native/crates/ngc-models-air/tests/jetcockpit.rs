//! buildJetCockpit (game/js/jetcockpit.js), the build, against tools/golden/models/jetcockpit.mjs: the tree, every
//! mesh's geometry and material, the hit boxes, the lamps, the canvases' sizes.

mod common;

use common::{Count, Pairing, TexMap, check_geometries, check_paired_materials, check_tree, totals};
use ngc_golden::{Golden, Tol, f64s};
use ngc_models_air::jetcockpit::{JetLamp, PanelFo1, build_jet_cockpit, jeye};

#[test]
fn hornet_cockpit_build_against_the_js() {
    let g = Golden::load("models/jetcockpit.json");
    let b = &g.case("build")["output"];
    let mut c = build_jet_cockpit();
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
    let (mut nh, mut nl) = (0, 0);
    for (o, w) in objs.iter().zip(ow) {
        if let Some(sw) = w.get("sw") {
            let h = c.hits.iter().find(|h| h.object == *o).expect("a hit box");
            assert_eq!(h.id, sw.as_str().unwrap());
            assert_eq!(h.label, w["label"].as_str().unwrap());
            nh += 1;
        }
        if let Some(l) = w.get("lamp") {
            let Some((_, JetLamp::Caption { on, off, .. })) =
                c.lamps.iter().find(|(_, x)| matches!(x, JetLamp::Caption { object, .. } if object == o))
            else {
                panic!("a caption lamp")
            };
            tex.check("lamp.on", Some(on), &l[0]);
            tex.check("lamp.off", Some(off), &l[1]);
            nl += 1;
        }
        if let Some(l) = w.get("lampColour") {
            let Some((_, JetLamp::Colour { on, off, .. })) =
                c.lamps.iter().find(|(_, x)| matches!(x, JetLamp::Colour { object, .. } if object == o))
            else {
                panic!("a colour lamp")
            };
            assert_eq!([*on as f64, *off as f64].to_vec(), f64s(l));
            nl += 1;
        }
    }
    assert_eq!(nh, c.hits.len());
    assert_eq!(nl, c.lamps.len());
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
    for (x, y) in jeye().to_array().iter().zip(f64s(&b["JEYE"])) {
        k.num("JEYE", *x, y, Tol::EXACT);
    }
    assert_eq!(PanelFo1::DDI.to_vec(), f64s(&b["PANEL_FO1"]["ddi"]));
    assert_eq!(PanelFo1::CAUT.to_vec(), f64s(&b["PANEL_FO1"]["caut"]));
    println!("{nh} hit boxes, {nl} lamps, {} canvases; totals: {}", tw.len(), totals(&c.model, &[]));
}
