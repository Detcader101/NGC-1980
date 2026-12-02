//! buildTomcatCockpit (game/js/units/air/tomcatcockpit.js), the build, against tools/golden/models/tomcatcockpit.mjs:
//! the tree, every mesh's geometry and material, the hit boxes, the lamps, the canvases' sizes.

mod common;

use common::{Count, Pairing, TexMap, check_geometries, check_paired_materials, check_tree, totals};
use ngc_golden::{Golden, Tol, f64s};
use ngc_models_air::tomcatcockpit::{ADVS, CAUTS, MODES, build_tomcat_cockpit, teye};

#[test]
fn tomcat_cockpit_build_against_the_js() {
    let g = Golden::load("models/tomcatcockpit.json");
    let b = &g.case("build")["output"];
    let t0 = std::time::Instant::now();
    let mut c = build_tomcat_cockpit();
    let ms = t0.elapsed().as_secs_f64() * 1e3;
    let mut pairing = Pairing::default();
    let mut k = Count::default();
    let ow = b["objects"].as_array().unwrap();
    let objs = check_tree("build", &mut c.model, ow, true, &[c.pilot_person], &mut pairing, &mut k);
    println!("build: {} objects, {ms:.0} ms; world matrices {}", ow.len(), k.share());
    let t = check_geometries(&objs, &c.model, ow, b["geometries"].as_array().unwrap());
    println!("{}", t.summary("geometry"));
    let mut tex = TexMap::default();
    let mw = &g.case("materials")["output"];
    let (np, mc) = check_paired_materials(&c.model, &pairing, &mw["materials"], &mut tex);
    println!("materials: {np} paired, {}", mc.share());
    // hit boxes, lamps, the matrix auto-update flags
    let mut nh = 0;
    let mut nl = 0;
    for (o, w) in objs.iter().zip(ow) {
        assert_eq!(c.model.graph[*o].matrix_auto_update, w["matrixAutoUpdate"].as_bool().unwrap(), "matrixAutoUpdate");
        if let Some(sw) = w.get("sw") {
            let h = c.hits.iter().find(|h| h.object == *o).expect("a hit box");
            assert_eq!(h.id, sw.as_str().unwrap());
            assert_eq!(h.label, w["label"].as_str().unwrap());
            assert_eq!(h.seat as u64, w["seat"].as_u64().unwrap(), "{}", h.id);
            nh += 1;
        }
        if let Some(l) = w.get("lamp") {
            let (_, lamp) = c.lamps.iter().find(|(_, x)| x.object == *o).expect("a lamp");
            tex.check("lamp.on", Some(&lamp.on), &l[0]);
            tex.check("lamp.off", Some(&lamp.off), &l[1]);
            nl += 1;
        }
    }
    assert_eq!(nh, c.hits.len());
    assert_eq!(nl, c.lamps.len());
    // the canvases: every JS texture paired with one of ours, sizes equal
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
    println!("{nh} hit boxes, {nl} lamps, {} canvases drawn on ({} named here)", tw.len(), c.canvases.len());
    for (e, w) in teye().iter().zip(b["TEYE"].as_array().unwrap()) {
        for (x, y) in e.to_array().iter().zip(f64s(w)) {
            k.num("TEYE", *x, y, Tol::EXACT);
        }
    }
    let strs = |v: &ngc_golden::Value| {
        v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(CAUTS.to_vec(), strs(&b["CAUTS"]));
    assert_eq!(ADVS.to_vec(), strs(&b["ADVS"]));
    assert_eq!(MODES.to_vec(), strs(&b["MODES"]));
    println!("totals: {}", totals(&c.model, &[]));
}
